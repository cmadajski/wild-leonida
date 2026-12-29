//! Local-only smoke test using PengVIn 0.3.3's loader, not the SDK mock.
//! Invoked by playtest.py in a fresh directory with only our checked package.

use pengvin_runtime::mods::{HostServices, load_offline};
use std::{env, path::Path};

fn main() {
    let folder = env::args_os().nth(1).expect("missing test mods folder");
    let enabled = env::args().nth(2).as_deref() == Some("enabled");
    // SAFETY: playtest.py supplies an isolated folder containing only the
    // locally built, trusted Wild Leonida library. No game image is mapped.
    let host = unsafe { load_offline(Path::new(&folder), HostServices::noop()) }.unwrap();
    let loaded = host.active_mod_ids();
    host.tick(1, true); // synthetic readiness, not evidence of gameplay
    host.shutdown();
    if enabled {
        assert_eq!(loaded, ["wild-leonida"]);
    } else {
        assert!(loaded.is_empty(), "unexpected mods: {loaded:?}");
    }
}
