// SPDX-License-Identifier: AGPL-3.0-or-later

use super::ExtractedImage;
use base64::{engine::general_purpose::STANDARD as BASE64, Engine as _};
use image::codecs::png::PngEncoder;
use image::{ColorType, ImageEncoder};
use lopdf::{Document, Object, ObjectId};
use std::collections::HashSet;

const MAX_IMAGE_DIM: u32 = 16_384;
const MAX_IMAGE_PIXELS: u64 = 64_000_000;
const MAX_IMAGE_STREAM_BYTES: usize = 128 * 1024 * 1024;

pub fn extract_page_images(
    doc: &Document,
    page_id: ObjectId,
    page_num: u32,
    warnings: &mut Vec<String>,
) -> Vec<ExtractedImage> {
    let mut out = Vec::new();
    let mut seen_ids = HashSet::new();

    let xobjects = collect_page_xobjects(doc, page_id);
    let mut img_index = 1u32;

    for xobj_id in xobjects {
        if !seen_ids.insert(xobj_id) {
            continue;
        }
        let Ok(obj) = doc.get_object(xobj_id) else {
            continue;
        };
        let Ok(stream) = obj.as_stream() else {
            continue;
        };
        let is_image = stream
            .dict
            .get(b"Subtype")
            .ok()
            .and_then(|o| o.as_name().ok())
            .map(|n| n == b"Image")
            .unwrap_or(false);

        if !is_image {
            continue;
        }

        let width = stream
            .dict
            .get(b"Width")
            .ok()
            .and_then(|o| o.as_i64().ok())
            .and_then(|v| u32::try_from(v).ok());
        let height = stream
            .dict
            .get(b"Height")
            .ok()
            .and_then(|o| o.as_i64().ok())
            .and_then(|v| u32::try_from(v).ok());

        let filter = extract_primary_filter(&stream.dict);

        match filter.as_deref() {
            Some("DCTDecode") => {
                if stream.content.len() > MAX_IMAGE_STREAM_BYTES {
                    warnings.push(format!(
                        "Page {page_num}: skipped JPEG image exceeding {} MB limit.",
                        MAX_IMAGE_STREAM_BYTES / (1024 * 1024)
                    ));
                    continue;
                }
                let filename = format!("page_{page_num}_img_{img_index}.jpg");
                let data_base64 = BASE64.encode(&stream.content);
                out.push(ExtractedImage {
                    id: format!("p{page_num}_i{img_index}"),
                    filename,
                    page: page_num,
                    mime_type: "image/jpeg".to_string(),
                    width,
                    height,
                    data_base64,
                });
                img_index += 1;
            }
            Some("FlateDecode") | None => {
                let (Some(w), Some(h)) = (width, height) else {
                    continue;
                };
                if w == 0
                    || h == 0
                    || w > MAX_IMAGE_DIM
                    || h > MAX_IMAGE_DIM
                    || (w as u64).checked_mul(h as u64).map_or(true, |p| p > MAX_IMAGE_PIXELS)
                {
                    warnings.push(format!(
                        "Page {page_num}: skipped image with invalid or oversized dimensions ({w}x{h})."
                    ));
                    continue;
                }
                let bpc = stream
                    .dict
                    .get(b"BitsPerComponent")
                    .ok()
                    .and_then(|o| o.as_i64().ok())
                    .unwrap_or(8);
                if bpc != 8 {
                    warnings.push(format!(
                        "Page {page_num}: skipped image with {bpc}-bit color depth."
                    ));
                    continue;
                }

                let color_space = extract_color_space(doc, &stream.dict);
                let raw_bytes = match filter.as_deref() {
                    Some("FlateDecode") => match super::decompress_flate_bounded(
                        &stream.content,
                        MAX_IMAGE_STREAM_BYTES,
                    ) {
                        Some(b) => b,
                        None => {
                            warnings.push(format!(
                                "Page {page_num}: skipped image exceeding decompression limit or invalid stream."
                            ));
                            continue;
                        }
                    },
                    _ => {
                        if stream.content.len() > MAX_IMAGE_STREAM_BYTES {
                            warnings.push(format!(
                                "Page {page_num}: skipped uncompressed image exceeding stream limit."
                            ));
                            continue;
                        }
                        stream.content.clone()
                    }
                };

                let Some(pixels) = (w as usize).checked_mul(h as usize) else {
                    continue;
                };
                let Some(rgb_len) = pixels.checked_mul(3) else {
                    continue;
                };

                let color_type = match color_space.as_deref() {
                    Some("DeviceRGB") => {
                        if raw_bytes.len() < rgb_len {
                            continue;
                        }
                        ColorType::Rgb8
                    }
                    Some("DeviceGray") => {
                        if raw_bytes.len() < pixels {
                            continue;
                        }
                        ColorType::L8
                    }
                    _ => {
                        // Infer from buffer length if ColorSpace is indirect/complex
                        if raw_bytes.len() == rgb_len {
                            ColorType::Rgb8
                        } else if raw_bytes.len() == pixels {
                            ColorType::L8
                        } else {
                            continue;
                        }
                    }
                };

                let expected_len = match color_type {
                    ColorType::Rgb8 => rgb_len,
                    ColorType::L8 => pixels,
                    _ => continue,
                };

                let mut png_buf = Vec::new();
                let encoder = PngEncoder::new(&mut png_buf);
                if encoder
                    .write_image(&raw_bytes[..expected_len], w, h, color_type.into())
                    .is_ok()
                {
                    let filename = format!("page_{page_num}_img_{img_index}.png");
                    let data_base64 = BASE64.encode(&png_buf);
                    out.push(ExtractedImage {
                        id: format!("p{page_num}_i{img_index}"),
                        filename,
                        page: page_num,
                        mime_type: "image/png".to_string(),
                        width: Some(w),
                        height: Some(h),
                        data_base64,
                    });
                    img_index += 1;
                }
            }
            Some(other) => {
                warnings.push(format!(
                    "Page {page_num}: skipped unsupported image encoding ({other})."
                ));
            }
        }
    }

    out
}

fn collect_page_xobjects(doc: &Document, page_id: ObjectId) -> Vec<ObjectId> {
    let mut ids = Vec::new();
    let Ok((res_opt, res_ids)) = doc.get_page_resources(page_id) else {
        return ids;
    };

    let mut res_dicts: Vec<&lopdf::Dictionary> = Vec::new();
    if let Some(d) = res_opt {
        res_dicts.push(d);
    }
    for rid in res_ids {
        if let Ok(d) = doc.get_dictionary(rid) {
            res_dicts.push(d);
        }
    }

    for res_dict in res_dicts {
        let Ok(xobj_obj) = res_dict.get(b"XObject") else {
            continue;
        };
        let xobj_dict = match xobj_obj {
            Object::Dictionary(d) => d,
            Object::Reference(r) => match doc.get_dictionary(*r) {
                Ok(d) => d,
                Err(_) => continue,
            },
            _ => continue,
        };

        for (_, val) in xobj_dict.iter() {
            if let Ok(id) = val.as_reference() {
                ids.push(id);
            }
        }
    }
    ids
}

fn extract_primary_filter(dict: &lopdf::Dictionary) -> Option<String> {
    let filter_obj = dict.get(b"Filter").ok()?;
    match filter_obj {
        Object::Name(n) => Some(String::from_utf8_lossy(n).to_string()),
        Object::Array(arr) => arr
            .first()
            .and_then(|o| o.as_name().ok())
            .map(|n| String::from_utf8_lossy(n).to_string()),
        _ => None,
    }
}

fn extract_color_space(doc: &Document, dict: &lopdf::Dictionary) -> Option<String> {
    let cs_obj = dict.get(b"ColorSpace").ok()?;
    match cs_obj {
        Object::Name(n) => Some(String::from_utf8_lossy(n).to_string()),
        Object::Reference(r) => doc
            .get_object(*r)
            .ok()
            .and_then(|o| o.as_name().ok())
            .map(|n| String::from_utf8_lossy(n).to_string()),
        _ => None,
    }
}
