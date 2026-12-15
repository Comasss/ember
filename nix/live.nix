# Starts the pinned Discord for Linux with Ember's loader in a VM, signed into the account of
# plugin-harness's Discord (`plugin-harness serve`), and runs the harness's probe against it. The
# VM has no network: Discord's own names resolve to a TLS proxy in front of the harness.
#
# The VM run (`.run`) records `verdict`, `report.txt` and, when a check failed, `screen.png`, and
# only fails when the VM itself does. The check around it fails unless the verdict is passed or
# skipped. Skipped means only drawing checks failed while Discord showed its access screen: the
# harness's account has no Phoenix access, Ember never opens that screen, and none of the app is
# drawn behind it. docs/live-test.md has the rest.
{
  pkgs,
  harness,
  loader,
  plugins,
  tls,
  distro,
  version,
}:

let
  inherit (pkgs) lib;

  discord = pkgs.runCommand "discord-${version}" { nativeBuildInputs = [ pkgs.brotli ]; } ''
    mkdir -p $out
    brotli -dc <${distro} | tar -x -C $out --strip-components=1 files
  '';

  # The FHS env drops LD_PRELOAD on its way in, so it is set on the inside. The loader and the
  # harness reach the guest through the test script alone, so editing either leaves the guest
  # system as it was and skips rebuilding its dozen derivations.
  inner = pkgs.writeShellScript "discord-with-ember" ''
    export LD_PRELOAD=''${EMBER_LOADER:?}
    export GIO_EXTRA_MODULES=${pkgs.glib-networking}/lib/gio/modules
    exe=$(find ${discord}/bin -maxdepth 1 -type f \( -name discord-phoenix -o -name 'Discord*' \) | head -n 1)
    exec "$exe" "$@"
  '';
  fhs = pkgs.buildFHSEnv (
    pkgs.appimageTools.defaultFhsEnvArgs
    // {
      name = "discord-with-ember";
      runScript = inner;
    }
  );

  # gnome-keyring 50.0 registers a caller from an idle callback and aborts on a secrets call that
  # reaches it first, which Discord's first read did in 1 run of about 50.
  keyring = pkgs.gnome-keyring.overrideAttrs (old: {
    postPatch = (old.postPatch or "") + ''
      sed -i '/^gkd_secret_service_get_pkcs11_session/,$ s/^\tclient = g_hash_table_lookup (self->clients, caller);/\tgkd_secret_service_ensure_client (self, caller);\n&/' \
        daemon/dbus/gkd-secret-service.c
      grep -c 'gkd_secret_service_ensure_client (self, caller);' daemon/dbus/gkd-secret-service.c | grep -qx 4
    '';
  });

  session = {
    XDG_RUNTIME_DIR = "/run/user/1000";
    DBUS_SESSION_BUS_ADDRESS = "unix:path=/run/user/1000/bus";
    WAYLAND_DISPLAY = "wayland-1";
    WLR_BACKENDS = "headless";
    WLR_RENDERER = "pixman";
    WLR_LIBINPUT_NO_DEVICES = "1";
    SSL_CERT_FILE = "${tls}/ca.pem";
    LIBDISCORD_DATA_DIR = "/home/alice/discord";
    EMBER_DEVTOOLS = "1";
    EMBER_LOADER = "${loader}/lib/libphoenix.so";
  };
  plugin-harness = lib.getExe' harness "plugin-harness";
  as = "sudo -u alice env ${
    lib.concatStringsSep " " (lib.mapAttrsToList (name: value: "${name}=${value}") session)
  }";

  run = pkgs.testers.runNixOSTest {
  name = "ember-live-linux-x86_64";

  nodes.machine = {
    virtualisation = {
      memorySize = 4096;
      cores = 4;
    };

    networking.hosts."127.0.0.1" = [
      "discord.com"
      "gateway.discord.gg"
      "remote-auth-gateway.discord.gg"
      "cdn.discordapp.com"
      "media.discordapp.net"
      "status.discord.com"
      "latency.discord.media"
    ];

    time.timeZone = "UTC";
    hardware.graphics.enable = true;
    users.users.alice = {
      isNormalUser = true;
      uid = 1000;
    };
    environment.systemPackages = [
      pkgs.curl
      pkgs.grim
      pkgs.libsecret
      pkgs.sway
      pkgs.tesseract
      fhs
    ];

    systemd.services.harness-tls = {
      wantedBy = [ "multi-user.target" ];
      serviceConfig.ExecStart = "${lib.getExe pkgs.socat} OPENSSL-LISTEN:443,bind=127.0.0.1,fork,reuseaddr,cert=${tls}/proxy.pem,verify=0 TCP:127.0.0.1:8080";
    };
  };

  testScript = ''
    import os
    import re

    out = os.environ["out"]

    machine.wait_for_unit("multi-user.target")
    machine.succeed("systemd-run --unit=harness-discord ${plugin-harness} serve 127.0.0.1:8080")
    machine.wait_for_open_port(8080)
    machine.wait_for_open_port(443)
    machine.succeed("loginctl enable-linger alice")
    machine.wait_for_file("/run/user/1000/bus")

    # One daemon under the user manager, in place of any the bus started with no password. A
    # second one left the tokens locked on a busy builder, and Discord then came up signed out.
    machine.succeed(
        "${as} systemd-run --user --unit=keyring ${pkgs.runtimeShell} -c"
        " 'printf check | ${keyring}/bin/gnome-keyring-daemon --replace --foreground --unlock --components=secrets'"
    )
    machine.wait_until_succeeds("${as} busctl --user status org.freedesktop.secrets", timeout=60)
    for service in ["com.discord.libdiscord.storage", "com.discord.libdiscord.storage.integrated"]:
        for name in ["1:token", "multi:1:token"]:
            machine.succeed(
                f"${as} sh -c 'printf %070d 0 | secret-tool store --label={name} application rust-keyring service {service} target default username {name}'"
            )
    held = "${as} secret-tool lookup application rust-keyring service com.discord.libdiscord.storage target default username 1:token"
    machine.succeed(f"{held} | grep -q 0")
    machine.succeed("${as} mkdir /home/alice/discord")
    machine.succeed("${as} ${plugin-harness} sign-in /home/alice/discord")
    machine.succeed("${as} mkdir -p /home/alice/discord/ember/plugins")
    machine.succeed("${as} sh -c 'cp ${plugins}/plugins/*.wasm /home/alice/discord/ember/plugins/'")
    # The probe installs the canary itself, and a first start would open Ember's welcome dialog
    # over everything.
    machine.succeed("${as} rm -f /home/alice/discord/ember/plugins/canary.wasm")
    machine.succeed("${as} sh -c 'echo onboarded=true > /home/alice/discord/ember/launcher.conf'")

    machine.succeed("${as} sh -c 'sway > /home/alice/sway.log 2>&1 &'")
    machine.wait_for_file("/run/user/1000/wayland-1")
    machine.succeed("${as} sh -c 'discord-with-ember > /home/alice/discord.log 2>&1 &'")

    machine.succeed(f"{held} | grep -q 0")
    status, report = machine.execute(
        "${as} ${plugin-harness} live 127.0.0.1:4242 /home/alice/discord 127.0.0.1:8080 discord-with-ember ${plugins}/plugins/canary.wasm"
    )
    print(report)
    verdict = "passed" if status == 0 else "failed"
    if status != 0:
        machine.succeed("${as} grim /home/alice/screen.png")
        machine.copy_from_machine("/home/alice/screen.png")
        # Discord's own words on its access screen, read off the screen. Text that only looks
        # alike never makes the run pass: it can only turn drawing failures into skips.
        seen = machine.succeed("${as} tesseract /home/alice/screen.png stdout 2>/dev/null || true")
        words = " ".join(seen.split())
        # Both its heading and its sentence, as Discord draws the screen for an account without
        # access.
        access_screen = bool(
            re.search(r"\bNo Access\b", words)
            and re.search(r"only available for select users", words, re.IGNORECASE)
        )
        print(f"access screen on screen: {access_screen}")
        print("screen text: " + words[:600])
        # Exit 3: only drawing checks failed. Anything else stays a failure.
        if status == 3 and access_screen:
            verdict = "skipped"
        print(machine.succeed("grep -i -E 'phoenix (WARN|ERROR)|warn\\]' /home/alice/discord.log | cut -c1-300 || true"))
    os.makedirs(out, exist_ok=True)
    with open(os.path.join(out, "verdict"), "w") as file:
        file.write(verdict + "\n")
    with open(os.path.join(out, "report.txt"), "w") as file:
        file.write(report)
    print(f"verdict: {verdict}")
  '';
};
in
pkgs.runCommand "ember-live-linux-x86_64-verdict" { passthru = { inherit run; }; } ''
  cat ${run}/report.txt
  verdict=$(cat ${run}/verdict)
  case $verdict in
    passed) ;;
    skipped) echo "SKIPPED: the drawing checks, since Discord showed its access screen (${run}/screen.png)" ;;
    *) echo "FAILED: see ${run}/report.txt and ${run}/screen.png"; exit 1 ;;
  esac
  mkdir $out
  echo "$verdict" > $out/verdict
''
