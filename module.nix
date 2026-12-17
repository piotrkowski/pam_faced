self:
{ config, lib, pkgs, ... }:
let
  cfg = config.services.pam_faced;
  path = [ "services" "pam_faced" ];
in {
  imports = [
    (lib.mkAliasOptionModule (path ++ [ "pam" "timeoutSeconds" ]) (path ++ [ "settings" "video" "timeout" ]))
  ];

  options.services.pam_faced = {
    enable = lib.mkEnableOption "face authentication with an external faced daemon";
    package = lib.mkOption {
      type = lib.types.package;
      default = self.packages.${pkgs.stdenv.hostPlatform.system}.default;
      description = "Package providing pam_faced.so.";
    };
    control = lib.mkOption {
      type = lib.types.enum [ "required" "sufficient" "requisite" "optional" ];
      default = "required";
      description = "PAM control flag. Sufficient permits a face match instead of a password.";
    };
    settings.video.timeout = lib.mkOption {
      type = lib.types.ints.between 1 10;
      default = 3;
      description = "Scan budget in seconds.";
    };
    settings.core.disabled = lib.mkEnableOption "disabling all face authentication rules";
    pam.text = lib.mkOption {
      type = lib.types.nullOr (lib.types.addCheck lib.types.singleLineStr
        (text: builtins.stringLength text <= 160 && builtins.match ".*[^[:space:]].*" text != null
          && builtins.match ".*[[:cntrl:]#].*" text == null && !(lib.hasInfix "\\" text)));
      default = null;
      example = "Looking for your face...";
      description = "Optional PAM text shown when the camera starts, if supported by the locker.";
    };
    pam.services = lib.mkOption {
      type = lib.types.listOf (lib.types.strMatching "[a-zA-Z0-9_-][a-zA-Z0-9_.-]*");
      default = [];
      description = "Local screen locker PAM services to enable.";
    };
  };

  config = lib.mkIf (cfg.enable && !cfg.settings.core.disabled) {
    security.pam.services = lib.genAttrs cfg.pam.services (name: {
      enable = true;
      rules.auth.faced = {
        order = config.security.pam.services.${name}.rules.auth.unix.order - 1;
        inherit (cfg) control;
        modulePath = "${cfg.package}/lib/security/pam_faced.so";
        settings.text = lib.mkDefault (if name == "xscreensaver" then null else cfg.pam.text);
        settings.timeout = cfg.settings.video.timeout;
      };
    });
  };
}
