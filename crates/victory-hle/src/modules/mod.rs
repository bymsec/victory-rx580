//! Implementations, one module per area of the console API.
//!
//! Adding an API: write an `extern "system"` function named exactly like
//! the import, then list it with `hle_export!` in the module's `module()`.
//! Run `victory census` over your titles to see what is still missing.
//!
//! Planned areas (driven by census results, not by completeness):
//! `file` (package paths), `thread` (TLS callbacks for title threads),
//! `xaudio2`, `xstore` stubs.

#[cfg(windows)]
pub mod apu;
pub mod audio;
pub mod bink;
pub mod cheat;
pub mod d3d12x;
pub mod display;
pub mod dsp;
#[cfg(windows)]
pub mod dstorage;
#[cfg(windows)]
pub mod fidelityfx;
#[cfg(windows)]
pub mod files;
pub mod gameinput;
pub mod kernel;
#[cfg(windows)]
pub mod lifecycle;
#[cfg(windows)]
pub mod media;
#[cfg(windows)]
pub mod net;
pub mod rpcrt4;
pub mod speech;
pub mod storage;
pub mod xasync;
pub mod xg;
pub mod xgame;
pub mod xgameruntime;
pub mod xgamesave;
pub mod xgameui;
#[cfg(windows)]
pub mod xmem;
pub mod xnetworking;
pub mod xpackage;
pub mod xstore;
pub mod xsystem;
pub mod xuser;

use crate::HleModule;

pub(crate) fn all() -> Vec<HleModule> {
    let mut all = vec![
        kernel::module(),
        xgameruntime::module(),
        gameinput::module(),
        d3d12x::module(),
        audio::module(),
        dsp::module(),
        xg::module(),
    ];
    #[cfg(windows)]
    all.push(apu::module());
    #[cfg(windows)]
    all.push(media::module());
    #[cfg(windows)]
    all.push(dstorage::module());
    #[cfg(windows)]
    all.push(files::module());
    #[cfg(windows)]
    all.push(lifecycle::module());
    #[cfg(windows)]
    all.push(net::module());
    all.push(rpcrt4::module());
    #[cfg(windows)]
    all.push(xmem::module());
    #[cfg(windows)]
    all.push(xsystem::module());
    #[cfg(windows)]
    if fidelityfx::serving() {
        all.push(fidelityfx::module());
    }
    all
}

/// `VICTORY_TRAINER=1` (off by default; `LARP_TRAINER=1` and `DARNER_TRAINER=1` work too):
/// maps a shared controller page at `0x5A52_4F58_0000` for mod menus (Z-ROX) so controller
/// navigation inside the menu is held back from the title. Ported from Darner / Zettrox's
/// `cgbj-controller-hold.patch` (Z-ROX) via LarpCity, GPL-3.0.
pub(crate) fn trainer() -> bool {
    static ON: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ON.get_or_init(|| {
        trainer_said(std::env::var_os("VICTORY_TRAINER").as_deref())
            || trainer_said(std::env::var_os("LARP_TRAINER").as_deref())
            || trainer_said(std::env::var_os("DARNER_TRAINER").as_deref())
    })
}

/// Whether a value of a trainer switch turns it on.
fn trainer_said(value: Option<&std::ffi::OsStr>) -> bool {
    value
        .and_then(std::ffi::OsStr::to_str)
        .is_some_and(|v| v.trim() == "1")
}

#[cfg(test)]
#[test]
fn the_trainer_switch_ignores_surrounding_whitespace() {
    use std::ffi::OsStr;
    // cmd keeps the space in `set VICTORY_TRAINER=1 && victory ...`.
    for on in ["1", "1 ", " 1", "1\r\n"] {
        assert!(trainer_said(Some(OsStr::new(on))), "{on:?} turns it on");
    }
    for off in ["0", "", " ", "10", "on"] {
        assert!(
            !trainer_said(Some(OsStr::new(off))),
            "{off:?} leaves it off"
        );
    }
    assert!(!trainer_said(None));
}
