use std::process::ExitCode;
use std::process::Termination;

#[cfg(target_os = "linux")]
use nsh_platform_linux as platform;
#[cfg(target_os = "macos")]
use nsh_platform_macos as platform;
#[cfg(target_os = "windows")]
use nsh_platform_windows as platform;

use crate::App;

// ── Constants ────────────────────────────────────────────────────────────────
const FONT: &[u8] = include_bytes!("../assets/JetBrainsMono.woff2");

// ── Functions ────────────────────────────────────────────────────────────────
pub fn run_desktop() -> ExitCode {
    platform::set_ui_sets(vec![nsh_base::registry_of([
        nsh_base::parts::core as nsh_base::parts::Part
    ])]);

    let root = platform::Root::of::<App>().font(FONT);
    platform::run_app(
        platform::AppSource::Rust(root),
        platform::AppOptions {
            app_id: "dev.bise.app".into(),
            title: "Bise".into(),
            size: (1180, 780),
            ..Default::default()
        },
    )
    .report()
}
