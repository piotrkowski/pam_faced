{ self, pkgs }:
{
  name = "pam-faced-lockers";

  nodes.machine = {
    imports = [ self.nixosModules.default ];
    virtualisation.memorySize = 2048;
    virtualisation.cores = 2;
    users.users.alice = {
      isNormalUser = true;
      initialPassword = "fixture";
    };
    users.users.faced = {
      isSystemUser = true;
      group = "faced";
    };
    users.groups.faced = {};
    services.pam_faced = {
      enable = true;
      pam.text = "Looking for your face...";
      pam.services = [
        "swaylock" "gtklock" "waylock" "hyprlock"
        "i3lock" "i3lock-color" "xsecurelock" "xlock" "xscreensaver" "face-test"
      ];
      control = "sufficient";
      settings.video.timeout = 1;
    };
    security.pam.services.face-required.rules.auth.faced = {
      order = 900;
      control = "required";
      modulePath = "${self.packages.${pkgs.stdenv.hostPlatform.system}.default}/lib/security/pam_faced.so";
    };
    systemd.services.faced = {
      wantedBy = [ "multi-user.target" ];
      serviceConfig = {
        User = "faced";
        RuntimeDirectory = "faced";
        ExecStart = "${pkgs.python3}/bin/python ${./server.py}";
      };
    };
    environment.etc."locker-profiles.json".text = builtins.toJSON self.lib.lockers;
    fonts.packages = [ pkgs.dejavu_fonts ];
    hardware.graphics.enable = true;
    services.xscreensaver.enable = true;
    environment.systemPackages = with pkgs; [
      python3 pamtester xorg-server xdotool sway maim
      swaylock hyprlock gtklock waylock i3lock xsecurelock xlockmore xscreensaver
      (writeShellScriptBin "swaylock-effects" ''exec ${swaylock-effects}/bin/swaylock "$@"'')
      (writeShellScriptBin "i3lock-color" ''exec ${i3lock-color}/bin/i3lock-color "$@"'')
    ];
  };

  testScript = ''
    from datetime import timedelta
    machine.wait_for_unit("multi-user.target")
    machine.wait_for_file("/run/faced/faced.sock")
    machine.fail("grep -F text= /etc/pam.d/xscreensaver")
    machine.succeed("install -d -m700 -o alice /run/locker-test")
    machine.succeed("install -d -m755 -o alice /run/face-test")
    machine.succeed("runuser -u alice -- env XDG_DATA_DIRS=/run/current-system/sw/share XDG_RUNTIME_DIR=/run/locker-test dbus-run-session python ${./lockers.py}", timeout=timedelta(minutes=4))
    machine.copy_from_machine("/run/locker-test/screens")
  '';
}
