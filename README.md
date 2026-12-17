# pam_faced

An experimental Rust PAM module that adds face recognition to Linux screen lockers.

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/noctalia-dark.png">
    <img align="absmiddle" width="76" alt="Noctalia face scan" src="assets/noctalia-light.png">
  </picture>
  &emsp;&emsp;
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/scan-dark.png">
    <img align="absmiddle" width="102" alt="Face recognition" src="assets/scan-light.png">
  </picture>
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
