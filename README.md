# pam_faced

<p>
  <a href="assets/scan-light.png#gh-light-mode-only"><img align="right" width="44" alt="Play face recognition animation" title="Play face recognition animation" src="assets/previews/scan-light.png"></a>
  <a href="assets/scan-dark.png#gh-dark-mode-only"><img align="right" width="44" alt="Play face recognition animation" title="Play face recognition animation" src="assets/previews/scan-dark.png"></a>
  <a href="assets/noctalia-light.png#gh-light-mode-only"><img align="right" width="32" alt="Play Noctalia face scan animation" title="Play Noctalia face scan animation" src="assets/previews/noctalia-light.png"></a>
  <a href="assets/noctalia-dark.png#gh-dark-mode-only"><img align="right" width="32" alt="Play Noctalia face scan animation" title="Play Noctalia face scan animation" src="assets/previews/noctalia-dark.png"></a>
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

## Optional scan message

The scan message is off by default. Use one of these options.

- NixOS — `services.pam_faced.pam.text = "Looking for your face...";`
- Linux-PAM — append `[text=Looking for your face...]` to the module arguments.

XScreenSaver 6.15 can block on informational messages. NixOS omits the message for `xscreensaver`. Leave `text` unset for that service on other systems.

Some lockers only show their own indicator. The flake exposes [native settings](lockers.nix) under `lib.lockers`. Pass `args` or `env` to the locker, or merge `hyprlock.config` into your theme. For XSecureLock, enable the dedicated `xsecurelock` PAM service.
