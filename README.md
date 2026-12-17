# pam_faced

<p>
  <a href="assets/scan-light.png#gh-light-mode-only"><img align="right" width="44" alt="Play face recognition animation" title="Play face recognition animation" src="assets/previews/scan-light.png"></a>
  <a href="assets/scan-dark.png#gh-dark-mode-only"><img align="right" width="44" alt="Play face recognition animation" title="Play face recognition animation" src="assets/previews/scan-dark.png"></a>
  <a href="assets/noctalia-light.png#gh-light-mode-only"><img align="right" width="32" alt="Play Noctalia face scan animation" title="Play Noctalia face scan animation" src="assets/previews/noctalia-light.png"></a>
  <a href="assets/noctalia-dark.png#gh-dark-mode-only"><img align="right" width="32" alt="Play Noctalia face scan animation" title="Play Noctalia face scan animation" src="assets/previews/noctalia-dark.png"></a>
  An experimental Rust PAM module that adds face recognition to Linux screen lockers.
</p>

**Prerequisite** — A compatible `faced` service must already be running on `/run/faced/faced.sock`. Release packages contain only the PAM module and test tool. The [experimental daemon](#local-daemon) is available from source. Keep a separate way to log in.

## Install

Download one [release package](https://github.com/piotrkowski/pam_faced/releases) for your architecture. Verify it before installation with a recent GitHub CLI. Set `file` and `tag` to match your download.

```sh
file=./pam-faced_0.1.0-1_amd64.deb
tag=v0.1.0
repo=piotrkowski/pam_faced
gh release verify-asset "$tag" "$file" -R "$repo"
gh attestation verify "$file" -R "$repo" --source-ref "refs/tags/$tag" \
  --signer-workflow "$repo/.github/workflows/ci.yml" --deny-self-hosted-runners
```

| Distribution | Install after both checks pass |
| --- | --- |
| Debian / Ubuntu | `sudo apt install "$file"` |
| Fedora | `sudo dnf install "$file"` |
| Arch Linux | `sudo pacman -U "$file"` |

## Enroll and test

Run from your own desktop account. Skip enrollment if you already have a template.

```sh
sudo facectl enroll "$(id -un)"
faced-test
```

After a match, back up your locker's dedicated PAM file. Add `auth required pam_faced.so timeout=3` before password authentication. Test from a separate session before locking. To roll back, restore the file before uninstalling. Leave shared login and sudo stacks unchanged.

## NixOS

Use `github:piotrkowski/pam_faced/v0.1.0` as a flake input. Import its `nixosModules.default` instead of editing PAM files. Run `nix run github:piotrkowski/pam_faced/v0.1.0` to test enrollment.

```nix
services.pam_faced = {
  enable = true;
  pam.services = [ "swaylock" ];
  control = "required";
  settings.video.timeout = 3;
};
```

- `required` (default) — You need both a face match and your password.
- `sufficient` — A face match or your password unlocks the screen.

### Local daemon

Use a flake revision that includes `daemon.enable` (after v0.1.0). Start with `pam.services = []` and no other `faced` service. Select the built-in IR camera from `/dev/v4l/by-path/`. Only 640×360 GREY is supported.

```nix
services.pam_faced = {
  enable = true;
  daemon.enable = true;
  daemon.device = "/dev/v4l/by-path/REPLACE-WITH-YOUR-CAMERA-video-index0";
};
```

```sh
run0 -- /run/current-system/sw/bin/facectl enroll "$(id -un)"
facectl status "$(id -un)"
faced-test
```

Look ahead, turn to each side, then look ahead again. Use `replace` to update or `remove` to delete a template. The daemon stores face vectors in `/var/lib/pam-faced`. It does not save images. Remove templates before reusing accounts.

Optional `daemon.prewarmOnResume = true;` starts the camera on resume, even before a login attempt. It waits up to 500 ms after the first frame for a connection. Only exposures started after the authentication request can count. This option is off by default.

Nix fetches [pinned YuNet and SFace models](faced/models.json). The match threshold is experimental. There is no liveness check. [Biometric testing](https://github.com/piotrkowski/pam_faced/issues/2) is pending.

## Optional scan message

The scan message is off by default. Use one of these options.

- NixOS — `services.pam_faced.pam.text = "Looking for your face...";`
- Linux-PAM — append `[text=Looking for your face...]` to the module arguments.

XScreenSaver 6.15 can block on informational messages. NixOS omits the message for `xscreensaver`. Leave `text` unset for that service on other systems.

Some lockers only show their own indicator. The flake exposes [native settings](lockers.nix) under `lib.lockers`. Pass `args` or `env` to the locker, or merge `hyprlock.config` into your theme. For XSecureLock, enable the dedicated `xsecurelock` PAM service.

## Development

Run `cargo build --locked && cargo test --locked` with Linux-PAM development headers. Report vulnerabilities [privately](SECURITY.md).

To reproduce a package, check out its signed tag on Linux with the matching CPU architecture. Run `bash packaging/rebuild.sh` with Docker, rustup, curl and jq. Compare the files in `dist/` with the release checksums.

We use [SemVer](https://semver.org/). During 0.x, minor releases may break compatibility. Patch releases preserve it.
