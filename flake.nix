{
  description = "Face authentication for Linux screen lockers via PAM and faced";
  inputs.nixpkgs.url = "github:NixOS/nixpkgs/nixos-unstable";

  outputs = { self, nixpkgs }:
    let
      systems = [ "x86_64-linux" "aarch64-linux" ];
      eachSystem = nixpkgs.lib.genAttrs systems;
    in {
      packages = eachSystem (system:
        let pkgs = nixpkgs.legacyPackages.${system};
        in {
          ci-tools = pkgs.symlinkJoin {
            name = "pam-faced-ci-tools";
            paths = with pkgs; [ actionlint cargo-audit ruff syft ];
          };
          locker-tests = pkgs.testers.runNixOSTest (import ./tests/vm { inherit self pkgs; });
          default = pkgs.rustPlatform.buildRustPackage {
            pname = "pam_faced";
            version = (builtins.fromTOML (builtins.readFile ./Cargo.toml)).package.version;
            src = pkgs.lib.fileset.toSource {
              root = ./.;
              fileset = pkgs.lib.fileset.unions [ ./Cargo.toml ./Cargo.lock ./src ./tests/pam.rs ./assets ];
            };
            cargoLock.lockFile = ./Cargo.lock;
            buildInputs = [ pkgs.pam ];
            installPhase = ''
              install -Dm755 target/*/release/faced-test "$out/bin/faced-test"
              install -Dm755 target/*/release/libpam_faced.so "$out/lib/security/pam_faced.so"
              install -Dm644 -t "$out/share/pam_faced" assets/*.png
            '';
            postFixup = ''
              test -f ${pkgs.systemd}/lib/libnss_systemd.so.2
              patchelf --force-rpath --add-rpath ${pkgs.systemd}/lib "$out/bin/faced-test"
            '';
            meta = {
              mainProgram = "faced-test";
              license = pkgs.lib.licenses.mit;
              platforms = systems;
            };
          };
        });
      nixosModules.default = import ./module.nix self;
      lib.lockers = import ./lockers.nix;
      checks = eachSystem (system:
        let
          pkgs = nixpkgs.legacyPackages.${system};
          host = nixpkgs.lib.nixosSystem {
            inherit system;
            modules = [
              self.nixosModules.default
              {
                system.stateVersion = "26.05";
                services.pam_faced = {
                  enable = true;
                  pam.services = [ "swaylock" ];
                  pam.timeoutSeconds = 2;
                  control = "sufficient";
                };
              }
            ];
          };
          services = host.config.security.pam.services;
        in {
          package = self.packages.${system}.default;
          module = assert pkgs.lib.hasInfix "pam_faced.so timeout=2" services.swaylock.text;
            assert !(pkgs.lib.hasInfix "text=" services.swaylock.text);
            assert !(services.sudo.rules.auth ? faced);
            pkgs.writeText "swaylock-pam" services.swaylock.text;
          policy = pkgs.runCommand "pam-faced-policy" { nativeBuildInputs = [ pkgs.lean4 ]; } ''
            lean --run ${./proof/Policy.lean} > "$out"
            diff -u ${./src/policy.rs} "$out"
          '';
        });
    };
}
