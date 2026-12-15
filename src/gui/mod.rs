// SPDX-License-Identifier: AGPL-3.0-only
//! Native desktop entry point.

#[cfg(any(target_os = "linux", target_os = "macos", target_os = "windows"))]
pub(crate) fn run_window() -> anyhow::Result<()> {
    anyhow::ensure!(
        nsh_app_nsh::run_desktop() == std::process::ExitCode::SUCCESS,
        "native window exited unsuccessfully"
    );
    Ok(())
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
pub(crate) fn run_window() -> anyhow::Result<()> {
    anyhow::bail!("native desktop is not available on this platform")
}
