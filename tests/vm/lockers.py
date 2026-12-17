import json
import os
import subprocess as sp
import sys
import time
from pathlib import Path

runtime = Path(os.environ["XDG_RUNTIME_DIR"])
os.chdir(runtime)
mode = Path("/run/face-test/mode")
log = Path("/run/faced/requests")


def requests():
    return len(log.read_text().splitlines()) if log.exists() else 0


def check_pam(service, response, password, expected, silent=False):
    mode.write_text(response)
    count = requests()
    operation = "authenticate(PAM_SILENT)" if silent else "authenticate"
    proc = sp.run(
        ["pamtester", service, "alice", operation],
        input=password + "\n",
        text=True,
        capture_output=True,
        check=False,
        timeout=10,
    )
    expected_text = (
        service == "face-test" and response in ("accept", "reject") and not silent
    )
    assert (proc.stdout + proc.stderr).count("Looking for your face...") == int(
        expected_text
    ), (service, response, proc.stderr)
    assert (proc.returncode == 0) == expected and requests() == count + 1, (
        service,
        response,
    )


check_pam("face-test", "accept", "", True)
check_pam("face-test", "accept", "", True, silent=True)
check_pam("face-test", "reject", "fixture", True)
check_pam("face-test", "timeout", "fixture", True)
check_pam("face-test", "malformed", "fixture", True)
check_pam("face-test", "reject", "wrong", False)
check_pam("face-required", "accept", "fixture", True)
check_pam("face-required", "reject", "fixture", False)
check_pam("face-required", "accept", "wrong", False)

os.environ.update(
    DISPLAY=":1",
    WLR_BACKENDS="x11",
    WLR_RENDERER="pixman",
    WLR_LIBINPUT_NO_DEVICES="1",
    WAYLAND_DISPLAY="wayland-1",
    XSECURELOCK_SAVER="saver_blank",
    LIBGL_ALWAYS_SOFTWARE="1",
    XDG_SESSION_TYPE="wayland",
)
(runtime / "sway.conf").write_text("output * mode 800x600\nxwayland disable\n")
profiles = json.loads(Path("/etc/locker-profiles.json").read_text())
(runtime / "hypr.conf").write_text(
    profiles["hyprlock"]["config"] + "\ngeneral:disable_screencopy = true\n"
)
Path.home().joinpath(".xscreensaver").write_text("mode: blank\nlock: True\n")
x = sp.Popen(["Xvfb", ":1", "-screen", "0", "800x600x24", "-nolisten", "tcp"])
time.sleep(1.5)
cases = {
    "swaylock": "swaylock",
    "swaylock-effects": "swaylock-effects",
    "waylock": "waylock",
    "gtklock": "gtklock",
    "hyprlock": "hyprlock -c hypr.conf",
    "i3lock": "i3lock -n",
    "i3lock-color": "i3lock-color -n",
    "xlockmore": "xlock -mode blank",
    "xsecurelock": "xsecurelock",
    "xscreensaver": "xscreensaver -no-splash",
}
screens = runtime / "screens"
screens.mkdir()


def exercise(name, command, accept):
    wayland = name in ("swaylock", "swaylock-effects", "waylock", "gtklock", "hyprlock")
    sway = locker = None
    try:
        if wayland:
            sway = sp.Popen(
                ["sway", "-c", "sway.conf"],
                env={k: v for k, v in os.environ.items() if k != "WAYLAND_DISPLAY"},
            )
            for _ in range(50):
                if (runtime / "wayland-1").exists():
                    break
                time.sleep(0.1)
            assert sway.poll() is None
            sp.run(["xdotool", "mousemove", "400", "300"], check=True)
        else:
            os.environ.pop("WAYLAND_DISPLAY", None)
            os.environ["XDG_SESSION_TYPE"] = "x11"
        mode.write_text("accept" if accept else "reject")
        count = requests()
        profile = profiles.get(name, {})
        locker = sp.Popen(
            [*command.split(), *profile.get("args", [])],
            env={
                **os.environ,
                **profile.get("env", {}),
                "GDK_BACKEND": "wayland" if wayland else "x11",
            },
        )
        if name == "xscreensaver":
            time.sleep(1.5)
            sp.run(["xscreensaver-command", "-lock"], check=True)
        for index, key in enumerate(["automatic", "Return", "x", "Return"]):
            if key != "automatic":
                sp.run(["xdotool", "key", key], check=True)
            for _ in range(80 if index == 0 else 35):
                if requests() > count:
                    break
                time.sleep(0.025)
            if requests() > count:
                break
        assert requests() > count, f"no scan, exit={locker.poll()}"
        if accept:
            time.sleep(0.15)
            sp.run(
                ["maim", "-u", str(screens / (name + ".png"))], check=True, timeout=5
            )
        else:
            time.sleep(3.8)
            assert locker.poll() is None
            sp.run(
                ["maim", "-u", str(screens / (name + "-denied.png"))],
                check=True,
                timeout=5,
            )
        if name == "xscreensaver":
            time.sleep(1.5)
            status = sp.check_output(["xscreensaver-command", "-time"], text=True)
            assert ("non-blanked" in status) == accept, status
        elif accept:
            assert locker.wait(timeout=5) == 0
        print(
            "PASS",
            name,
            "match" if accept else "denial",
            index,
            key,
            flush=True,
            file=sys.stderr,
        )
    finally:
        for process in [locker, sway]:
            if process and process.poll() is None:
                process.terminate()
                try:
                    process.wait(timeout=1)
                except sp.TimeoutExpired:
                    process.kill()
                    process.wait()


errors = []
for name, command in cases.items():
    for accept in [True, False]:
        try:
            exercise(name, command, accept)
        except (AssertionError, OSError, sp.SubprocessError) as error:
            print("FAIL", name, accept, repr(error), flush=True, file=sys.stderr)
            errors.append((name, accept))
x.terminate()
x.wait(timeout=5)
assert not errors, errors
