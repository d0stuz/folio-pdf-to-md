// SPDX-License-Identifier: AGPL-3.0-or-later

use super::PdfMetadata;
use lopdf::content::Content;
use lopdf::{Dictionary, Document, Encoding, Object, ObjectId};
use std::collections::HashMap;

const MAX_CMAP_STREAM_BYTES: usize = 4 * 1024 * 1024;
const MAX_CMAP_RANGE_LEN: u32 = 0xFFFF;
const MAX_CMAP_ENTRIES: usize = 65_536;

#[derive(Debug, Clone)]
pub struct TextSpan {
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub font_size: f32,
    pub is_bold: bool,
    pub is_italic: bool,
    pub is_monospace: bool,
    pub page: u32,
}

#[derive(Debug, Clone)]
pub struct LinkAnnot {
    pub uri: String,
    pub rect: [f32; 4],
}

#[derive(Debug, Clone)]
pub struct ParsedPage {
    pub page_num: u32,
    pub spans: Vec<TextSpan>,
    pub links: Vec<LinkAnnot>,
}

struct FontMeta<'a> {
    is_bold: bool,
    is_italic: bool,
    is_monospace: bool,
    to_unicode: Option<CustomCMap>,
    encoding: Option<Encoding<'a>>,
}

#[derive(Debug, Clone)]
struct GraphicsState {
    ctm_scale: f32,
    font_key: Option<Vec<u8>>,
    font_size: f32,
    leading: f32,
}

impl Default for GraphicsState {
    fn default() -> Self {
        Self {
            ctm_scale: 1.0,
            font_key: None,
            font_size: 11.0,
            leading: 13.0,
        }
    }
}

pub fn extract_metadata(doc: &Document, page_count: usize) -> PdfMetadata {
    let mut meta = PdfMetadata {
        page_count,
        ..Default::default()
    };

    if let Ok(info_ref) = doc.trailer.get(b"Info").and_then(|o| o.as_reference()) {
        if let Ok(info_dict) = doc.get_dictionary(info_ref) {
            meta.title = read_pdf_string(info_dict, b"Title");
            meta.author = read_pdf_string(info_dict, b"Author");
            meta.subject = read_pdf_string(info_dict, b"Subject");
            meta.creator = read_pdf_string(info_dict, b"Creator");
        }
    }

    meta
}

fn read_pdf_string(dict: &Dictionary, key: &[u8]) -> Option<String> {
    let obj = dict.get(key).ok()?;
    let bytes = match obj {
        Object::String(b, _) => b,
        _ => return None,
    };
    let decoded = decode_pdf_bytes_fallback(bytes);
    let trimmed = decoded.trim().to_string();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed)
    }
}

pub fn parse_page(
    doc: &Document,
    page_id: ObjectId,
    page_num: u32,
    warnings: &mut Vec<String>,
) -> ParsedPage {
    let fonts = collect_page_fonts(doc, page_id);
    let links = collect_page_links(doc, page_id);
    let mut spans = Vec::new();

    if let Ok(content_bytes) = doc.get_page_content(page_id) {
        if let Ok(content) = Content::decode(&content_bytes) {
            spans = extract_spans_from_content(&content, &fonts, page_num);
        }
    }

    let has_text = spans.iter().any(|s| !s.text.trim().is_empty());
    if !has_text {
        // Fallback to lopdf's built-in text extraction if stream parsing yielded no text
        match doc.extract_text(&[page_num]) {
            Ok(raw) if !raw.trim().is_empty() => {
                let mut y = 760.0f32;
                for line in raw.lines() {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() {
                        spans.push(TextSpan {
                            text: trimmed.to_string(),
                            x: 72.0,
                            y,
                            font_size: 11.0,
                            is_bold: false,
                            is_italic: false,
                            is_monospace: false,
                            page: page_num,
                        });
                    }
                    y -= 15.0;
                }
            }
            Ok(_) => {}
            Err(e) => {
                warnings.push(format!("Page {page_num}: text extraction fallback failed ({e})."));
            }
        }
    }

    ParsedPage {
        page_num,
        spans,
        links,
    }
}

fn collect_page_fonts<'a>(doc: &'a Document, page_id: ObjectId) -> HashMap<Vec<u8>, FontMeta<'a>> {
    let mut map = HashMap::new();
    let Ok(font_dicts) = doc.get_page_fonts(page_id) else {
        return map;
    };

    for (key, dict) in font_dicts {
        let base_font = dict
            .get(b"BaseFont")
            .ok()
            .and_then(|o| o.as_name().ok())
            .map(|n| String::from_utf8_lossy(n).to_ascii_lowercase())
            .unwrap_or_default();

        let is_bold = base_font.contains("bold")
            || base_font.contains("heavy")
            || base_font.contains("black")
            || base_font.contains("semibold")
            || base_font.contains("demi");
        let is_italic = base_font.contains("italic") || base_font.contains("oblique");
        let is_monospace = base_font.contains("courier")
            || base_font.contains("mono")
            || base_font.contains("consolas")
            || base_font.contains("menlo")
            || base_font.contains("fira")
            || base_font.contains("jetbrains")
            || base_font.contains("typewriter");

        let to_unicode = dict
            .get_deref(b"ToUnicode", doc)
            .ok()
            .and_then(|o| o.as_stream().ok())
            .and_then(|s| read_bounded_stream_bytes(s, MAX_CMAP_STREAM_BYTES))
            .and_then(|bytes| parse_to_unicode_cmap(&bytes));

        let encoding = dict.get_font_encoding(doc).ok();

        map.insert(
            key,
            FontMeta {
                is_bold,
                is_italic,
                is_monospace,
                to_unicode,
                encoding,
            },
        );
    }

    map
}

fn collect_page_links(doc: &Document, page_id: ObjectId) -> Vec<LinkAnnot> {
    let mut links = Vec::new();
    let Ok(page_dict) = doc.get_dictionary(page_id) else {
        return links;
    };
    let Ok(annots_obj) = page_dict.get(b"Annots") else {
        return links;
    };
    let annots_arr = match annots_obj {
        Object::Array(a) => a.clone(),
        Object::Reference(r) => match doc.get_object(*r).and_then(|o| o.as_array()) {
            Ok(a) => a.clone(),
            Err(_) => return links,
        },
        _ => return links,
    };

    for item in annots_arr {
        let dict = match item {
            Object::Reference(r) => match doc.get_dictionary(r) {
                Ok(d) => d,
                Err(_) => continue,
            },
            Object::Dictionary(ref d) => d,
            _ => continue,
        };
        let is_link = dict
            .get(b"Subtype")
            .ok()
            .and_then(|o| o.as_name().ok())
            .map(|n| n == b"Link")
            .unwrap_or(false);
        if !is_link {
            continue;
        }

        let rect = dict
            .get(b"Rect")
            .ok()
            .and_then(|o| o.as_array().ok())
            .and_then(|arr| {
                if arr.len() == 4 {
                    Some([
                        obj_to_f32(&arr[0])?,
                        obj_to_f32(&arr[1])?,
                        obj_to_f32(&arr[2])?,
                        obj_to_f32(&arr[3])?,
                    ])
                } else {
                    None
                }
            })
            .unwrap_or([0.0, 0.0, 0.0, 0.0]);

        let action_dict = match dict.get(b"A") {
            Ok(Object::Dictionary(d)) => Some(d),
            Ok(Object::Reference(r)) => doc.get_dictionary(*r).ok(),
            _ => None,
        };

        if let Some(a_dict) = action_dict {
            if let Some(uri) = read_pdf_string(a_dict, b"URI") {
                if is_allowed_link_uri(&uri) {
                    links.push(LinkAnnot { uri, rect });
                }
            }
        }
    }

    links
}

fn extract_spans_from_content(
    content: &Content,
    fonts: &HashMap<Vec<u8>, FontMeta<'_>>,
    page_num: u32,
) -> Vec<TextSpan> {
    let mut spans = Vec::new();
    let mut state = GraphicsState::default();
    let mut stack: Vec<GraphicsState> = Vec::new();

    let mut in_text = false;
    let mut tm = [1.0f32, 0.0, 0.0, 1.0, 0.0, 0.0];
    let mut line_x = 0.0f32;
    let mut line_y = 0.0f32;

    for op in &content.operations {
        match op.operator.as_str() {
            "q" => stack.push(state.clone()),
            "Q" => {
                if let Some(prev) = stack.pop() {
                    state = prev;
                }
            }
            "cm" => {
                if op.operands.len() == 6 {
                    if let (Some(a), Some(d)) = (obj_to_f32(&op.operands[0]), obj_to_f32(&op.operands[3])) {
                        let scale = ((a.abs() + d.abs()) * 0.5).max(0.1);
                        state.ctm_scale *= scale;
                    }
                }
            }
            "BT" => {
                in_text = true;
                tm = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];
                line_x = 0.0;
                line_y = 0.0;
            }
            "ET" => {
                in_text = false;
            }
            "Tf" => {
                if op.operands.len() >= 2 {
                    if let Ok(name) = op.operands[0].as_name() {
                        state.font_key = Some(name.to_vec());
                    }
                    if let Some(sz) = obj_to_f32(&op.operands[1]) {
                        if sz > 0.0 {
                            state.font_size = sz;
                        }
                    }
                }
            }
            "TL" => {
                if let Some(tl) = op.operands.first().and_then(obj_to_f32) {
                    state.leading = tl;
                }
            }
            "Tm" => {
                if op.operands.len() == 6 {
                    for i in 0..6 {
                        if let Some(v) = obj_to_f32(&op.operands[i]) {
                            tm[i] = v;
                        }
                    }
                    line_x = tm[4];
                    line_y = tm[5];
                }
            }
            "Td" => {
                if op.operands.len() >= 2 {
                    let tx = obj_to_f32(&op.operands[0]).unwrap_or(0.0);
                    let ty = obj_to_f32(&op.operands[1]).unwrap_or(0.0);
                    line_x += tx;
                    line_y += ty;
                    tm[4] = line_x;
                    tm[5] = line_y;
                }
            }
            "TD" => {
                if op.operands.len() >= 2 {
                    let tx = obj_to_f32(&op.operands[0]).unwrap_or(0.0);
                    let ty = obj_to_f32(&op.operands[1]).unwrap_or(0.0);
                    state.leading = -ty;
                    line_x += tx;
                    line_y += ty;
                    tm[4] = line_x;
                    tm[5] = line_y;
                }
            }
            "T*" => {
                line_y -= state.leading;
                tm[4] = line_x;
                tm[5] = line_y;
            }
            "Tj" | "'" | "\"" => {
                if !in_text {
                    continue;
                }
                if op.operator == "'" || op.operator == "\"" {
                    line_y -= state.leading;
                    tm[4] = line_x;
                    tm[5] = line_y;
                }
                if let Some(bytes) = op.operands.last().and_then(extract_string_bytes) {
                    let font_meta = state.font_key.as_ref().and_then(|k| fonts.get(k));
                    let text = decode_span_bytes(&bytes, font_meta);
                    emit_span_text(
                        text,
                        &state,
                        font_meta,
                        tm,
                        page_num,
                        &mut spans,
                        &mut tm[4],
                    );
                }
            }
            "TJ" => {
                if !in_text {
                    continue;
                }
                if let Some(Object::Array(arr)) = op.operands.first() {
                    let font_meta = state.font_key.as_ref().and_then(|k| fonts.get(k));
                    let mut text = String::new();
                    for item in arr {
                        match item {
                            Object::String(b, _) => {
                                text.push_str(&decode_span_bytes(b, font_meta));
                            }
                            Object::Integer(kern) if *kern < -180 => {
                                if !text.ends_with(' ') {
                                    text.push(' ');
                                }
                            }
                            Object::Real(kern) if *kern < -180.0 => {
                                if !text.ends_with(' ') {
                                    text.push(' ');
                                }
                            }
                            _ => {}
                        }
                    }
                    emit_span_text(
                        text,
                        &state,
                        font_meta,
                        tm,
                        page_num,
                        &mut spans,
                        &mut tm[4],
                    );
                }
            }
            _ => {}
        }
    }

    spans
}

fn emit_span_text(
    text: String,
    state: &GraphicsState,
    font_meta: Option<&FontMeta<'_>>,
    tm: [f32; 6],
    page_num: u32,
    spans: &mut Vec<TextSpan>,
    cursor_x: &mut f32,
) {
    if text.is_empty() {
        return;
    }

    let tm_scale = ((tm[0].hypot(tm[1]) + tm[2].hypot(tm[3])) * 0.5).max(0.1);
    let effective_size = (state.font_size * tm_scale * state.ctm_scale).clamp(4.0, 120.0);

    let x = *cursor_x;
    let y = tm[5];

    // Advance approximate cursor X for consecutive Tj calls on same line
    let approx_width = (text.chars().count() as f32) * effective_size * 0.48;
    *cursor_x += approx_width;

    spans.push(TextSpan {
        text,
        x,
        y,
        font_size: effective_size,
        is_bold: font_meta.map(|m| m.is_bold).unwrap_or(false),
        is_italic: font_meta.map(|m| m.is_italic).unwrap_or(false),
        is_monospace: font_meta.map(|m| m.is_monospace).unwrap_or(false),
        page: page_num,
    });
}

fn decode_span_bytes(bytes: &[u8], font_meta: Option<&FontMeta<'_>>) -> String {
    if let Some(cmap) = font_meta.and_then(|m| m.to_unicode.as_ref()) {
        return cmap.decode(bytes);
    }
    if let Some(enc) = font_meta.and_then(|m| m.encoding.as_ref()) {
        if let Ok(decoded) = Document::decode_text(enc, bytes) {
            return decoded;
        }
    }
    decode_pdf_bytes_fallback(bytes)
}

#[derive(Debug, Clone, Default)]
pub(crate) struct CustomCMap {
    codespaces: Vec<(u32, u32, usize)>,
    map_1byte: HashMap<u8, String>,
    map_2byte: HashMap<u16, String>,
}

impl CustomCMap {
    pub fn decode(&self, bytes: &[u8]) -> String {
        let has_2byte = self.codespaces.iter().any(|&(_, _, len)| len == 2)
            || !self.map_2byte.is_empty();
        let has_1byte = self.codespaces.iter().any(|&(_, _, len)| len == 1)
            || !self.map_1byte.is_empty();

        let mut out = String::new();
        let mut i = 0;
        while i < bytes.len() {
            if has_2byte && i + 1 < bytes.len() {
                let code = u16::from_be_bytes([bytes[i], bytes[i + 1]]);
                if let Some(s) = self.map_2byte.get(&code) {
                    out.push_str(s);
                    i += 2;
                    continue;
                }
                if !has_1byte {
                    if let Some(ch) = char::from_u32(code as u32) {
                        if !ch.is_control() {
                            out.push(ch);
                        }
                    }
                    i += 2;
                    continue;
                }
            }

            let b = bytes[i];
            if let Some(s) = self.map_1byte.get(&b) {
                out.push_str(s);
            } else if b >= 0x20 {
                out.push(b as char);
            }
            i += 1;
        }
        out
    }

    fn insert_mapping(&mut self, byte_len: usize, src: u32, dst: String) {
        if self.map_1byte.len() + self.map_2byte.len() >= MAX_CMAP_ENTRIES {
            return;
        }
        if byte_len <= 1 {
            self.map_1byte.insert(src as u8, dst);
        } else {
            self.map_2byte.insert(src as u16, dst);
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum CMapToken {
    Hex(String),
    Word(String),
    LBracket,
    RBracket,
}

fn tokenize_cmap(data: &[u8]) -> Vec<CMapToken> {
    let text = String::from_utf8_lossy(data);
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '%' {
            while i < chars.len() && chars[i] != '\n' && chars[i] != '\r' {
                i += 1;
            }
            continue;
        }
        if c == '<' {
            if i + 1 < chars.len() && chars[i + 1] == '<' {
                i += 2;
                continue;
            }
            i += 1;
            let mut hex = String::new();
            while i < chars.len() && chars[i] != '>' {
                if !chars[i].is_whitespace() {
                    hex.push(chars[i]);
                }
                i += 1;
            }
            if i < chars.len() && chars[i] == '>' {
                i += 1;
            }
            tokens.push(CMapToken::Hex(hex));
            continue;
        }
        if c == '>' && i + 1 < chars.len() && chars[i + 1] == '>' {
            i += 2;
            continue;
        }
        if c == '[' {
            tokens.push(CMapToken::LBracket);
            i += 1;
            continue;
        }
        if c == ']' {
            tokens.push(CMapToken::RBracket);
            i += 1;
            continue;
        }
        let mut word = String::new();
        while i < chars.len()
            && !chars[i].is_whitespace()
            && chars[i] != '<'
            && chars[i] != '>'
            && chars[i] != '['
            && chars[i] != ']'
            && chars[i] != '%'
        {
            word.push(chars[i]);
            i += 1;
        }
        if !word.is_empty() {
            tokens.push(CMapToken::Word(word));
        }
    }
    tokens
}

fn decode_utf16be_hex(hex: &str) -> Option<String> {
    if hex.is_empty() || !hex.is_ascii() {
        return None;
    }
    let padded = if hex.len() % 2 == 1 {
        format!("0{hex}")
    } else {
        hex.to_string()
    };
    let mut bytes = Vec::with_capacity(padded.len() / 2);
    for idx in (0..padded.len()).step_by(2) {
        let b = u8::from_str_radix(&padded[idx..idx + 2], 16).ok()?;
        bytes.push(b);
    }
    if bytes.len() == 1 {
        return Some((bytes[0] as char).to_string());
    }
    let u16s: Vec<u16> = bytes
        .chunks_exact(2)
        .map(|c| u16::from_be_bytes([c[0], c[1]]))
        .collect();
    Some(String::from_utf16_lossy(&u16s))
}

fn decode_utf16be_u16s(hex: &str) -> Option<Vec<u16>> {
    if hex.is_empty() || !hex.is_ascii() {
        return None;
    }
    let padded = if hex.len() % 2 == 1 {
        format!("0{hex}")
    } else {
        hex.to_string()
    };
    let mut bytes = Vec::with_capacity(padded.len() / 2);
    for idx in (0..padded.len()).step_by(2) {
        bytes.push(u8::from_str_radix(&padded[idx..idx + 2], 16).ok()?);
    }
    if bytes.len() == 1 {
        return Some(vec![bytes[0] as u16]);
    }
    Some(
        bytes
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect(),
    )
}

pub(crate) fn parse_to_unicode_cmap(data: &[u8]) -> Option<CustomCMap> {
    let tokens = tokenize_cmap(data);
    let mut cmap = CustomCMap::default();
    let mut i = 0;

    while i < tokens.len() {
        match &tokens[i] {
            CMapToken::Word(w) if w == "begincodespacerange" => {
                i += 1;
                while i + 1 < tokens.len() {
                    if let CMapToken::Word(end_w) = &tokens[i] {
                        if end_w == "endcodespacerange" {
                            i += 1;
                            break;
                        }
                    }
                    if let (CMapToken::Hex(s_hex), CMapToken::Hex(e_hex)) = (&tokens[i], &tokens[i + 1]) {
                        if let (Ok(s), Ok(e)) = (
                            u32::from_str_radix(s_hex, 16),
                            u32::from_str_radix(e_hex, 16),
                        ) {
                            let byte_len = (s_hex.len().max(e_hex.len()) + 1) / 2;
                            cmap.codespaces.push((s, e, byte_len));
                        }
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
            }
            CMapToken::Word(w) if w == "beginbfchar" => {
                i += 1;
                while i + 1 < tokens.len() {
                    if let CMapToken::Word(end_w) = &tokens[i] {
                        if end_w == "endbfchar" {
                            i += 1;
                            break;
                        }
                    }
                    if let (CMapToken::Hex(src_hex), CMapToken::Hex(dst_hex)) =
                        (&tokens[i], &tokens[i + 1])
                    {
                        if let (Ok(src), Some(dst)) =
                            (u32::from_str_radix(src_hex, 16), decode_utf16be_hex(dst_hex))
                        {
                            let byte_len = (src_hex.len() + 1) / 2;
                            cmap.insert_mapping(byte_len, src, dst);
                        }
                        i += 2;
                    } else {
                        i += 1;
                    }
                }
            }
            CMapToken::Word(w) if w == "beginbfrange" => {
                i += 1;
                while i + 2 < tokens.len() {
                    if let CMapToken::Word(end_w) = &tokens[i] {
                        if end_w == "endbfrange" {
                            i += 1;
                            break;
                        }
                    }
                    if let (CMapToken::Hex(s_hex), CMapToken::Hex(e_hex)) =
                        (&tokens[i], &tokens[i + 1])
                    {
                        let Ok(start) = u32::from_str_radix(s_hex, 16) else {
                            i += 1;
                            continue;
                        };
                        let Ok(end) = u32::from_str_radix(e_hex, 16) else {
                            i += 1;
                            continue;
                        };
                        let byte_len = (s_hex.len().max(e_hex.len()) + 1) / 2;

                        match &tokens[i + 2] {
                            CMapToken::Hex(dst_hex) => {
                                if start <= end && end - start <= MAX_CMAP_RANGE_LEN {
                                    if let Some(mut base_u16s) = decode_utf16be_u16s(dst_hex) {
                                        if let Some(&base_last) = base_u16s.last() {
                                            let last_idx = base_u16s.len() - 1;
                                            for code in start..=end {
                                                if cmap.map_1byte.len() + cmap.map_2byte.len()
                                                    >= MAX_CMAP_ENTRIES
                                                {
                                                    break;
                                                }
                                                let offset = (code - start) as u16;
                                                base_u16s[last_idx] =
                                                    base_last.saturating_add(offset);
                                                let s = String::from_utf16_lossy(&base_u16s);
                                                cmap.insert_mapping(byte_len, code, s);
                                            }
                                        }
                                    }
                                }
                                i += 3;
                            }
                            CMapToken::LBracket => {
                                let mut j = i + 3;
                                let mut code = start;
                                let range_ok = start <= end && end - start <= MAX_CMAP_RANGE_LEN;
                                while j < tokens.len() && tokens[j] != CMapToken::RBracket {
                                    if range_ok
                                        && cmap.map_1byte.len() + cmap.map_2byte.len()
                                            < MAX_CMAP_ENTRIES
                                    {
                                        if let CMapToken::Hex(item_hex) = &tokens[j] {
                                            if code <= end {
                                                if let Some(s) = decode_utf16be_hex(item_hex) {
                                                    cmap.insert_mapping(byte_len, code, s);
                                                }
                                            }
                                            code = code.saturating_add(1);
                                        }
                                    }
                                    j += 1;
                                }
                                i = if j < tokens.len() { j + 1 } else { j };
                            }
                            _ => {
                                i += 1;
                            }
                        }
                    } else {
                        i += 1;
                    }
                }
            }
            _ => {
                i += 1;
            }
        }
    }

    if cmap.map_1byte.is_empty() && cmap.map_2byte.is_empty() {
        None
    } else {
        Some(cmap)
    }
}

fn extract_string_bytes(obj: &Object) -> Option<Vec<u8>> {
    match obj {
        Object::String(b, _) => Some(b.clone()),
        _ => None,
    }
}

fn obj_to_f32(obj: &Object) -> Option<f32> {
    match obj {
        Object::Integer(i) => Some(*i as f32),
        Object::Real(f) => Some(*f),
        _ => None,
    }
}

fn decode_pdf_bytes_fallback(bytes: &[u8]) -> String {
    if bytes.len() >= 2 && bytes[0] == 0xFE && bytes[1] == 0xFF {
        let u16s: Vec<u16> = bytes[2..]
            .chunks_exact(2)
            .map(|c| u16::from_be_bytes([c[0], c[1]]))
            .collect();
        return String::from_utf16_lossy(&u16s);
    }

    // PDFDocEncoding / WinAnsi basic mapping for common punctuation
    let mut out = String::with_capacity(bytes.len());
    for &b in bytes {
        let ch = match b {
            0x80 => '€',
            0x85 => '…',
            0x91 => '‘',
            0x92 => '’',
            0x93 => '“',
            0x94 => '”',
            0x95 => '•',
            0x96 => '–',
            0x97 => '—',
            0xA0 => ' ',
            _ if b >= 0x20 || b == b'\t' || b == b'\n' || b == b'\r' => b as char,
            _ => continue,
        };
        out.push(ch);
    }
    out
}

pub(crate) fn is_allowed_link_uri(uri: &str) -> bool {
    let trimmed = uri.trim();
    if trimmed.is_empty() || trimmed.chars().any(|c| matches!(c, '\r' | '\n' | '\0')) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();
    lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:")
}

fn read_bounded_stream_bytes(stream: &lopdf::Stream, max_bytes: usize) -> Option<Vec<u8>> {
    let is_flate = match stream.dict.get(b"Filter").ok() {
        Some(Object::Name(n)) => n == b"FlateDecode",
        Some(Object::Array(arr)) => arr
            .first()
            .and_then(|o| o.as_name().ok())
            .map(|n| n == b"FlateDecode")
            .unwrap_or(false),
        _ => false,
    };
    if is_flate {
        super::decompress_flate_bounded(&stream.content, max_bytes)
    } else if stream.content.len() <= max_bytes {
        Some(stream.content.clone())
    } else {
        None
    }
}
