// SPDX-License-Identifier: AGPL-3.0-or-later

use crate::converter::{self, ConversionOptions, ConversionResult, ExtractedImage};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchExportItem {
    pub file_name: String,
    pub markdown: String,
    pub images: Vec<ExtractedImage>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchExportSummary {
    pub exported_count: usize,
    pub output_dir: String,
    pub files: Vec<String>,
}

#[tauri::command]
pub async fn convert_pdf(path: String, options: ConversionOptions) -> Result<ConversionResult, String> {
    let path_buf = PathBuf::from(&path);
    tauri::async_runtime::spawn_blocking(move || converter::convert_pdf_file(&path_buf, &options))
        .await
        .map_err(|e| format!("PDF conversion task failed: {e}"))?
        .map_err(|e| e.to_string())
}

#[tauri::command]
pub async fn save_markdown(
    output_path: String,
    markdown: String,
    images: Vec<ExtractedImage>,
    extract_images: bool,
) -> Result<String, String> {
    let out_path = PathBuf::from(&output_path);
    write_markdown_and_assets(&out_path, &markdown, &images, extract_images)?;
    Ok(out_path.to_string_lossy().to_string())
}

#[tauri::command]
pub async fn export_batch(
    items: Vec<BatchExportItem>,
    output_dir: String,
    extract_images: bool,
) -> Result<BatchExportSummary, String> {
    let dir = PathBuf::from(&output_dir);
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create output directory: {e}"))?;

    let mut written_files = Vec::new();
    for item in items {
        let stem = Path::new(&item.file_name)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("document");
        let md_path = dir.join(format!("{stem}.md"));
        write_markdown_and_assets(&md_path, &item.markdown, &item.images, extract_images)?;
        written_files.push(md_path.to_string_lossy().to_string());
    }

    Ok(BatchExportSummary {
        exported_count: written_files.len(),
        output_dir,
        files: written_files,
    })
}

#[tauri::command]
pub async fn reveal_in_explorer(path: String) -> Result<(), String> {
    let target = PathBuf::from(&path);
    #[cfg(target_os = "windows")]
    {
        if target.is_file() {
            std::process::Command::new("explorer")
                .arg(format!("/select,{}", target.to_string_lossy()))
                .spawn()
                .map_err(|e| format!("Failed to open Explorer: {e}"))?;
        } else {
            std::process::Command::new("explorer")
                .arg(target.to_string_lossy().to_string())
                .spawn()
                .map_err(|e| format!("Failed to open Explorer: {e}"))?;
        }
        return Ok(());
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = target;
        Err("reveal_in_explorer is only implemented for Windows".to_string())
    }
}

fn write_markdown_and_assets(
    md_path: &Path,
    markdown: &str,
    images: &[ExtractedImage],
    extract_images: bool,
) -> Result<(), String> {
    if let Some(parent) = md_path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("Failed to create parent folder: {e}"))?;
    }

    fs::write(md_path, markdown).map_err(|e| format!("Failed to write Markdown file: {e}"))?;

    if extract_images && !images.is_empty() {
        let stem = md_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("document");
        let assets_dir = md_path
            .parent()
            .unwrap_or_else(|| Path::new("."))
            .join(format!("{stem}_assets"));
        fs::create_dir_all(&assets_dir)
            .map_err(|e| format!("Failed to create assets directory: {e}"))?;

        for img in images {
            let bytes = BASE64
                .decode(&img.data_base64)
                .map_err(|e| format!("Failed to decode image '{}': {e}", img.filename))?;
            let img_path = assets_dir.join(&img.filename);
            fs::write(&img_path, bytes)
                .map_err(|e| format!("Failed to write image '{}': {e}", img.filename))?;
        }
    }

    Ok(())
}
