# Wild Leonida

Development probe for PengVIn 0.3.3 (ABI 1.9), single-player only. Off by default. **No live encounters yet.**

When enabled, this reports startup, player readiness and shutdown in `.pengvin/logs/wild-leonida.log` under the mods folder. No saves, world changes, external programs or network requests. Switch it off in Launcher → Mods before the next launch.

**Shift+F8** (rebindable) while standing on land in free roam: log your character's position, heading and ground height once. A brief message confirms the reading or explains why it was skipped. This is not a spawn command. No location is recorded without a request.

For a problem, report the runtime version and the probe's log lines. Not yet verified in-game.

Wild Leonida has no distribution license yet. Uses the MIT-licensed `pengvin-kit` and `pengvin-mod` (see `LICENSE-pengvin-mod`). The kit's Rust game wrappers were checked against the [ScriptHook VI NativeDB](https://github.com/modpapi/scripthook-vi) by modpapi ([CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)).
