let
  sway = [ "--inside-ver-color=12272b" "--ring-ver-color=65d6bf" "--text-ver-color=e0fff6" ];
in {
  swaylock.args = sway;
  swaylock-effects.args = sway;
  i3lock-color.args = [
    "--insidever-color=12272bff" "--ringver-color=65d6bfff"
    "--verif-color=e0fff6ff" "--verif-text=Checking..."
  ];
  xlockmore.args = [ "-validate" "Checking..." ];
  xsecurelock.env = {
    XSECURELOCK_PAM_SERVICE = "xsecurelock";
    XSECURELOCK_NO_PAM_RHOST = "1";
  };
  hyprlock.config = ''
    general {
      immediate_render = true
    }
    input-field {
      size = 240, 52
      fade_on_empty = false
      check_text = Checking...
      check_color = rgba(65d6bfff)
    }
  '';
}
