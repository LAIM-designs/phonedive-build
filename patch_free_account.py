#!/usr/bin/env python3
"""Make a PhoneDive source tree signable with a free Apple Account.

Free accounts cannot sign Network Extensions, so the embedded tunnel is removed
and the app uses the separate LocalDevVPN app, which gives the same 10.7.0.1 route.
Every edit must match exactly once, or the build stops.
"""
import pathlib
import sys

root = pathlib.Path(sys.argv[1]) / "ios"


def edit(name, *changes):
    path = root / name
    text = path.read_text(encoding="utf-8")
    for old, new in changes:
        if text.count(old) != 1:
            raise SystemExit(f"{name}: expected 1 match, found {text.count(old)}: {old[:70]!r}")
        text = text.replace(old, new)
    path.write_text(text, encoding="utf-8")
    print("patched", name)


project = root / "project.yml"
text = project.read_text(encoding="utf-8")
start, end = text.index("  PhoneDiveTunnel:\n"), text.index("  PhoneDiveActivity:\n")
project.write_text(text[:start] + text[end:], encoding="utf-8")
edit("project.yml",
     ("      - target: PhoneDiveTunnel\n        embed: true\n", ""),
     ("        CODE_SIGN_ENTITLEMENTS: Templates/EmbeddedTunnel/Host.entitlements\n", ""),
     ("        PhoneDiveTunnel: all\n", ""))
if "PhoneDiveTunnel" in project.read_text(encoding="utf-8"):
    raise SystemExit("project.yml still names the tunnel")

controller = (root / "PhoneDiveApp/PhoneController.swift").read_text(encoding="utf-8")
a = controller.index('        usingSharedVPN = false\n\n        statusMessage = L10n.t("ctrl.tunnel_starting")')
b = controller.index("    func stopTunnel() async {")
edit("PhoneDiveApp/PhoneController.swift",
     (controller[a:b],
      "        // Free-account build: LocalDevVPN is the only tunnel.\n"
      "        usingSharedVPN = false\n"
      '        statusMessage = "Open LocalDevVPN and tap Connect, then come back."\n'
      '        recordTimeline("localdevvpn-missing")\n'
      "    }\n\n"),
     ("if UserVPNLoopbackProbe.hasOtherVPN(), await UserVPNLoopbackProbe.returns() {",
      "if await UserVPNLoopbackProbe.returns() {"),
     ("            let saved = (try? await NETunnelProviderManager.loadAllFromPreferences()) ?? []\n"
      "            tunnelProfileMissing = saved.isEmpty\n"
      "            if !loadOnly && !tunnelProfileMissing { await ensureTunnelUp() }\n",
      "            tunnelProfileMissing = false\n"
      "            if !loadOnly { await ensureTunnelUp() }\n"))

edit("PhoneDiveApp/Resources/en.lproj/Localizable.strings",
     ('"pair.step1" = "Allow the local connection";', '"pair.step1" = "Connect LocalDevVPN";'),
     ('"pair.tunnel_body" = "iOS asks two questions: to add a VPN configuration, and to find devices on the local network. Tap Allow for each one. This connection stays inside this iPhone. It sends no data to the internet.";',
      '"pair.tunnel_body" = "Open the LocalDevVPN app and tap Connect. Come back here and tap Continue. If iOS asks about the local network, tap Allow.";'))
