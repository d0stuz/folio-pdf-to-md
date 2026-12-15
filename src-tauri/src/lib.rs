// SPDX-License-Identifier: AGPL-3.0-or-later

pub mod commands;
pub mod converter;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri::plugin::Builder::<tauri::Wry, ()>::new("nav-guard")
                .on_navigation(|_webview, url| {
                    url.scheme() == "tauri"
                        || url.as_str() == "about:blank"
                        || (url.scheme() == "http" && url.host_str() == Some("tauri.localhost"))
                        || (cfg!(debug_assertions)
                            && url.scheme() == "http"
                            && matches!(url.host_str(), Some("localhost" | "127.0.0.1")))
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            commands::convert_pdf,
            commands::save_markdown,
            commands::export_batch,
            commands::reveal_in_explorer,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
