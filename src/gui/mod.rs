// SPDX-License-Identifier: AGPL-3.0-only
//! Tauri desktop host and engine commands.

use tauri::WebviewUrl;
use tauri::WebviewWindowBuilder;

pub(crate) fn run_window() -> anyhow::Result<()> {
    let address = crate::web::start_desktop()?;
    let url: tauri::Url = format!("http://{address}/").parse()?;
    let app = tauri::Builder::default()
        .setup(move |app| {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::External(url.clone()))
                .title("Bise")
                .inner_size(1180.0, 780.0)
                .min_inner_size(760.0, 560.0)
                .build()?;
            Ok(())
        })
        .build(tauri::generate_context!("ui/tauri.conf.json"))
        .map_err(|error| anyhow::anyhow!("failed to run desktop window: {error}"))?;
    app.run(|_, _| {});
    Ok(())
}
