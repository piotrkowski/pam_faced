<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/noctalia-dark.png">
    <img align="absmiddle" width="42" alt="Noctalia face scan" src="assets/noctalia-light.png">
  </picture>
  pam_faced
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="assets/scan-dark.png">
    <img align="absmiddle" width="56" alt="Face recognition" src="assets/scan-light.png">
  </picture>
</h1>

Experimental Rust face authentication for Linux screen lockers. Requires Linux-PAM and a separately installed `faced` daemon with an enrolled user at `/run/faced/faced.sock`. Keep password recovery available. Cameras can be fooled.

Build with `cargo build --release` or `nix build`. Run `faced-test` for live timings. The animations are previews. PAM never renders them.

Import `nixosModules.default` and select your locker explicitly.

```nix
services.pam_faced = {
  enable = true;
  pam.services = [ "swaylock" ];
  control = "required";
  settings.video.timeout = 3;
};
```

`required` adds a factor. `sufficient` allows face unlock. Visage's `pam.timeoutSeconds` aliases Howdy's timeout above. Models and enrollment are separate.

`nix flake check` checks the package, NixOS configuration and Lean-generated protocol state machine. Lean covers event ordering, complete frames and the deadline flag. For a live isolated PAM test, run `cargo build && cargo test --test pam live_scan -- --ignored --nocapture`.
