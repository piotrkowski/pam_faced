# pam_faced

<p>
  <a href="assets/scan-light.png"><img align="right" width="72" alt="Play face recognition animation" title="Play face recognition animation" src="assets/previews/scan-light.png#gh-light-mode-only"></a>
  <a href="assets/scan-dark.png"><img align="right" width="72" alt="Play face recognition animation" title="Play face recognition animation" src="assets/previews/scan-dark.png#gh-dark-mode-only"></a>
  <a href="assets/noctalia-light.png"><img align="right" width="52" alt="Play Noctalia face scan animation" title="Play Noctalia face scan animation" src="assets/previews/noctalia-light.png#gh-light-mode-only"></a>
  <a href="assets/noctalia-dark.png"><img align="right" width="52" alt="Play Noctalia face scan animation" title="Play Noctalia face scan animation" src="assets/previews/noctalia-dark.png#gh-dark-mode-only"></a>
  An experimental Rust PAM module that adds face recognition to Linux screen lockers.
</p>

Install `faced` separately and enroll your face. Keep another way to log in if the camera fails.

## NixOS

Import `nixosModules.default` and select your screen locker.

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
