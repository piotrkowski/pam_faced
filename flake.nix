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
          daemon-tests = pkgs.testers.runNixOSTest (import ./tests/vm/daemon.nix { inherit self pkgs; });
          faced-models = pkgs.linkFarm "faced-models" (pkgs.lib.mapAttrsToList
            (name: pin: { inherit name; path = pkgs.fetchurl pin; })
            (builtins.fromJSON (builtins.readFile ./faced/models.json)));
          faced = pkgs.rustPlatform.buildRustPackage {
            pname = "faced";
            version = (builtins.fromTOML (builtins.readFile ./faced/Cargo.toml)).package.version;
            src = ./faced;
            cargoLock.lockFile = ./faced/Cargo.lock;
            nativeBuildInputs = [ pkgs.rustPlatform.bindgenHook ];
            FACED_MODEL_DIR = self.packages.${system}.faced-models;
            checkFlags = [ "--include-ignored" "--skip" "tests::capture" ];
          };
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
              install -Dm755 target/*/release/facectl "$out/bin/facectl"
              install -Dm755 target/*/release/faced-test "$out/bin/faced-test"
              install -Dm755 target/*/release/libpam_faced.so "$out/lib/security/pam_faced.so"
              install -Dm644 -t "$out/share/pam_faced" assets/*.png
            '';
            postFixup = ''
              test -f ${pkgs.systemd}/lib/libnss_systemd.so.2
              patchelf --force-rpath --add-rpath ${pkgs.systemd}/lib "$out/bin/faced-test" "$out/bin/facectl"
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
                  daemon.enable = true;
                  daemon.device = "/dev/v4l/by-path/test-video-index0";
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
          daemon = self.packages.${system}.faced;
          module = assert host.config.systemd.services.faced.serviceConfig.User == "faced";
            assert !(host.config.systemd.services.faced.environment ? FACED_PREWARM);
            assert !(pkgs.lib.hasInfix "USR1 faced.service" host.config.powerManagement.resumeCommands);
            assert pkgs.lib.hasInfix "pam_faced.so timeout=2" services.swaylock.text;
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
