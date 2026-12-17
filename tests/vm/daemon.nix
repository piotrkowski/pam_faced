{ self, pkgs }:
let
  sample = builtins.genList (index: if index == 0 then 1 else 0) 128;
  template = pkgs.writeText "synthetic-template" (builtins.toJSON {
    user = "alice";
    samples = builtins.genList (_: sample) 6;
  });
in {
  name = "faced";
  nodes.machine = {
    imports = [ self.nixosModules.default ];
    users.users.alice = {
      isNormalUser = true;
      uid = 1000;
    };
    services.pam_faced = {
      enable = true;
      daemon.enable = true;
      daemon.prewarmOnResume = true;
      daemon.device = "/dev/v4l/by-path/missing-video-index0";
    };
    environment.systemPackages = [ pkgs.pamtester ];
    security.pam.services.face-test.text = "auth required ${self.packages.${pkgs.stdenv.hostPlatform.system}.default}/lib/security/pam_faced.so timeout=1";
    virtualisation.memorySize = 1536;
  };
  testScript = ''
    machine.wait_for_unit("faced.service")
    machine.wait_for_file("/run/faced/faced.sock")
    machine.succeed("systemctl show -p Environment faced | grep -F FACED_PREWARM=1")
    pid = machine.succeed("systemctl show -p MainPID --value faced")
    machine.succeed("systemctl kill --kill-whom=main --signal=USR1 faced.service")
    path = "/var/lib/pam-faced/1000.sface-v1"
    machine.fail("facectl status alice")
    machine.fail("facectl enroll alice")
    machine.succeed(f"test ! -e {path}")
    machine.succeed(f"install -o faced -g faced -m600 ${template} {path}")
    machine.succeed("runuser -u alice -- facectl status alice")
    machine.fail(f"runuser -u alice -- cat {path}")
    machine.fail("runuser -u alice -- facectl remove alice")
    machine.fail("runuser -u alice -- faced-test")
    machine.fail("runuser -u alice -- pamtester face-test alice authenticate")
    machine.succeed("systemctl is-active faced.service")
    machine.fail("facectl enroll alice")
    machine.fail("facectl replace alice")
    machine.succeed(f"cmp ${template} {path}")
    machine.succeed("facectl remove alice")
    machine.fail("facectl status alice")
    machine.succeed(f"test ! -e {path}")
    assert pid == machine.succeed("systemctl show -p MainPID --value faced")
    machine.succeed("systemctl restart faced.service")
    machine.wait_for_file("/run/faced/faced.sock")
  '';
}
