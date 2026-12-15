// SPDX-License-Identifier: AGPL-3.0-or-later

pub mod images;
pub mod parser;
pub mod structure;

#[cfg(test)]
mod tests;

use flate2::read::ZlibDecoder;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::io::Read;
use std::path::Path;
use std::time::Instant;
use thiserror::Error;

pub const MAX_PDF_FILE_BYTES: u64 = 250 * 1024 * 1024;

#[derive(Debug, Error)]
pub enum ConvertError {
    #[error("Failed to open PDF: {0}")]
    Io(#[from] std::io::Error),
    #[error("Invalid or unsupported PDF structure: {0}")]
    Pdf(#[from] lopdf::Error),
    #[error("Invalid page range '{0}': {1}")]
    InvalidPageRange(String, String),
    #[error("PDF contains no pages")]
    EmptyDocument,
    #[error("PDF file size ({0} bytes) exceeds maximum allowed limit ({1} bytes)")]
    FileTooLarge(u64, u64),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionOptions {
    pub page_range: Option<String>,
    pub include_frontmatter: bool,
    pub extract_images: bool,
    pub detect_tables: bool,
    pub detect_headings: bool,
    pub page_breaks: bool,
    pub dehyphenate: bool,
}

impl Default for ConversionOptions {
    fn default() -> Self {
        Self {
            page_range: None,
            include_frontmatter: true,
            extract_images: true,
            detect_tables: true,
            detect_headings: true,
            page_breaks: true,
            dehyphenate: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PdfMetadata {
    pub title: Option<String>,
    pub author: Option<String>,
    pub subject: Option<String>,
    pub creator: Option<String>,
    pub page_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExtractedImage {
    pub id: String,
    pub filename: String,
    pub page: u32,
    pub mime_type: String,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub data_base64: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct DocumentStats {
    pub pages_total: usize,
    pub pages_converted: usize,
    pub word_count: usize,
    pub char_count: usize,
    pub heading_count: usize,
    pub table_count: usize,
    pub image_count: usize,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionResult {
    pub source_path: String,
    pub file_name: String,
    pub markdown: String,
    pub metadata: PdfMetadata,
    pub stats: DocumentStats,
    pub images: Vec<ExtractedImage>,
    pub warnings: Vec<String>,
}

/// Parses a 1-based page range specification like "1-3, 5, 7-9" into sorted unique page numbers.
pub fn parse_page_range(spec: &str, max_pages: usize) -> Result<Vec<u32>, ConvertError> {
    if max_pages == 0 {
        return Err(ConvertError::EmptyDocument);
    }
    let trimmed = spec.trim();
    if trimmed.is_empty() {
        return Ok((1..=max_pages as u32).collect());
    }

    let mut pages = BTreeSet::new();
    for part in trimmed.split(',') {
        let token = part.trim();
        if token.is_empty() {
            continue;
        }
        if let Some((start_s, end_s)) = token.split_once('-') {
            let start: u32 = start_s.trim().parse().map_err(|_| {
                ConvertError::InvalidPageRange(spec.to_string(), format!("invalid number '{start_s}'"))
            })?;
            let end: u32 = end_s.trim().parse().map_err(|_| {
                ConvertError::InvalidPageRange(spec.to_string(), format!("invalid number '{end_s}'"))
            })?;
            if start == 0 || end == 0 || start > end {
                return Err(ConvertError::InvalidPageRange(
                    spec.to_string(),
                    format!("invalid range '{token}'"),
                ));
            }
            if end as usize > max_pages {
                return Err(ConvertError::InvalidPageRange(
                    spec.to_string(),
                    format!("page {end} exceeds total pages ({max_pages})"),
                ));
            }
            for p in start..=end {
                pages.insert(p);
            }
        } else {
            let p: u32 = token.parse().map_err(|_| {
                ConvertError::InvalidPageRange(spec.to_string(), format!("invalid page '{token}'"))
            })?;
            if p == 0 || p as usize > max_pages {
                return Err(ConvertError::InvalidPageRange(
                    spec.to_string(),
                    format!("page {p} out of bounds (1..={max_pages})"),
                ));
            }
            pages.insert(p);
        }
    }

    if pages.is_empty() {
        return Ok((1..=max_pages as u32).collect());
    }

    Ok(pages.into_iter().collect())
}

/// Trims any leading non-PDF bytes before `%PDF-` and trailing non-PDF bytes after `%%EOF`.
pub fn sanitize_pdf_bytes(raw: &[u8]) -> (Vec<u8>, Vec<String>) {
    let mut warnings = Vec::new();
    let start = raw
        .windows(5)
        .position(|w| w == b"%PDF-")
        .unwrap_or(0);
    if start > 0 {
        warnings.push(format!("Trimmed {start} leading non-PDF bytes before %PDF- header."));
    }

    let sliced = &raw[start..];
    if let Some(eof_pos) = sliced.windows(5).rposition(|w| w == b"%%EOF") {
        let after_eof = &sliced[eof_pos + 5..];
        let has_trailing_junk = after_eof.iter().any(|b| !b.is_ascii_whitespace());
        if has_trailing_junk {
            warnings.push("Trimmed trailing non-PDF data after %%EOF.".to_string());
            let mut out = sliced[..eof_pos + 5].to_vec();
            out.push(b'\n');
            return (out, warnings);
        }
    }

    (sliced.to_vec(), warnings)
}

/// Decompresses a zlib/FlateDecode stream up to `max_bytes`, returning `None` if it exceeds the limit or fails.
pub(crate) fn decompress_flate_bounded(compressed: &[u8], max_bytes: usize) -> Option<Vec<u8>> {
    let decoder = ZlibDecoder::new(compressed);
    let mut limited = decoder.take((max_bytes as u64).saturating_add(1));
    let mut out = Vec::new();
    limited.read_to_end(&mut out).ok()?;
    if out.len() > max_bytes {
        return None;
    }
    Some(out)
}

pub fn convert_pdf_file(path: &Path, options: &ConversionOptions) -> Result<ConversionResult, ConvertError> {
    let start = Instant::now();
    let file_len = std::fs::metadata(path)?.len();
    if file_len > MAX_PDF_FILE_BYTES {
        return Err(ConvertError::FileTooLarge(file_len, MAX_PDF_FILE_BYTES));
    }
    let raw = std::fs::read(path)?;
    let (sanitized, sanitize_warnings) = sanitize_pdf_bytes(&raw);
    let doc = lopdf::Document::load_mem(&sanitized)?;
    let mut result = convert_loaded_document(&doc, path, options, start)?;
    if !sanitize_warnings.is_empty() {
        let mut combined = sanitize_warnings;
        combined.extend(result.warnings);
        result.warnings = combined;
    }
    Ok(result)
}

pub fn convert_loaded_document(
    doc: &lopdf::Document,
    source_path: &Path,
    options: &ConversionOptions,
    start: Instant,
) -> Result<ConversionResult, ConvertError> {
    let pages_map = doc.get_pages();
    let total_pages = pages_map.len();
    if total_pages == 0 {
        return Err(ConvertError::EmptyDocument);
    }

    let selected_pages = match &options.page_range {
        Some(spec) if !spec.trim().is_empty() => parse_page_range(spec, total_pages)?,
        _ => pages_map.keys().copied().collect(),
    };

    let mut metadata = parser::extract_metadata(doc, total_pages);
    let file_name = source_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("document.pdf")
        .to_string();

    if metadata.title.as_deref().map(str::trim).unwrap_or("").is_empty() {
        let stem = source_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("Untitled Document");
        metadata.title = Some(stem.to_string());
    }

    let stem = source_path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("document")
        .to_string();

    let mut warnings = Vec::new();
    let mut parsed_pages = Vec::with_capacity(selected_pages.len());
    let mut all_images = Vec::new();

    for &page_num in &selected_pages {
        let Some(&page_id) = pages_map.get(&page_num) else {
            warnings.push(format!("Page {page_num} not found in document tree."));
            continue;
        };

        let page_parse = parser::parse_page(doc, page_id, page_num, &mut warnings);
        parsed_pages.push(page_parse);

        if options.extract_images {
            let mut page_imgs = images::extract_page_images(doc, page_id, page_num, &mut warnings);
            all_images.append(&mut page_imgs);
        }
    }

    let (markdown, mut stats) = structure::build_markdown(
        &parsed_pages,
        &all_images,
        &metadata,
        &file_name,
        &stem,
        options,
    );

    stats.pages_total = total_pages;
    stats.pages_converted = selected_pages.len();
    stats.image_count = all_images.len();
    stats.duration_ms = start.elapsed().as_millis() as u64;

    Ok(ConversionResult {
        source_path: source_path.to_string_lossy().to_string(),
        file_name,
        markdown,
        metadata,
        stats,
        images: all_images,
        warnings,
    })
}
