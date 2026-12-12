// SPDX-License-Identifier: AGPL-3.0-only
//! Generates Tauri build metadata.

use std::io;

fn main() -> io::Result<()> {
    println!("cargo:rerun-if-changed=ui/dist");
    println!("cargo:rerun-if-changed=ui/tauri.conf.json");
    tauri_build::try_build(tauri_build::Attributes::new().config_path("ui/tauri.conf.json"))
        .map_err(io::Error::other)?;
    Ok(())
}
