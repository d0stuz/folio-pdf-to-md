// SPDX-License-Identifier: AGPL-3.0-or-later

use super::parser::{LinkAnnot, ParsedPage, TextSpan};
use super::{ConversionOptions, DocumentStats, ExtractedImage, PdfMetadata};
use chrono::Utc;
use std::collections::HashMap;

#[derive(Debug, Clone)]
struct Line {
    y: f32,
    x_min: f32,
    font_size: f32,
    is_bold: bool,
    is_monospace: bool,
    text: String,
    spans: Vec<TextSpan>,
}

pub fn build_markdown(
    pages: &[ParsedPage],
    images: &[ExtractedImage],
    metadata: &PdfMetadata,
    file_name: &str,
    stem: &str,
    options: &ConversionOptions,
) -> (String, DocumentStats) {
    let body_size = compute_body_font_size(pages);
    let mut out = String::new();
    let mut stats = DocumentStats::default();

    if options.include_frontmatter {
        out.push_str("---\n");
        if let Some(title) = &metadata.title {
            out.push_str(&format!("title: \"{}\"\n", escape_yaml(title)));
        }
        if let Some(author) = &metadata.author {
            out.push_str(&format!("author: \"{}\"\n", escape_yaml(author)));
        }
        out.push_str(&format!("source: \"{}\"\n", escape_yaml(file_name)));
        out.push_str(&format!("pages: {}\n", metadata.page_count));
        out.push_str(&format!(
            "converted_at: \"{}\"\n",
            Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
        ));
        out.push_str("---\n\n");
    }

    let mut images_by_page: HashMap<u32, Vec<&ExtractedImage>> = HashMap::new();
    for img in images {
        images_by_page.entry(img.page).or_default().push(img);
    }

    let mut page_outputs = Vec::new();
    for page in pages {
        let lines = group_spans_into_lines(&page.spans);
        let mut page_md = render_page_lines(&lines, &page.links, body_size, options, &mut stats);

        if options.extract_images {
            if let Some(page_imgs) = images_by_page.get(&page.page_num) {
                if !page_md.is_empty() {
                    page_md.push_str("\n\n");
                }
                for (idx, img) in page_imgs.iter().enumerate() {
                    if idx > 0 {
                        page_md.push('\n');
                    }
                    page_md.push_str(&format!(
                        "![Image (Page {})](./{}_assets/{})",
                        page.page_num, stem, img.filename
                    ));
                }
            }
        }

        if !page_md.trim().is_empty() {
            page_outputs.push(page_md.trim().to_string());
        }
    }

    let separator = if options.page_breaks { "\n\n---\n\n" } else { "\n\n" };
    out.push_str(&page_outputs.join(separator));
    if !out.ends_with('\n') {
        out.push('\n');
    }

    stats.word_count = out.split_whitespace().count();
    stats.char_count = out.chars().count();

    (out, stats)
}

fn escape_yaml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => {}
            c => out.push(c),
        }
    }
    out
}

fn compute_body_font_size(pages: &[ParsedPage]) -> f32 {
    let mut weights: HashMap<i32, usize> = HashMap::new();
    for p in pages {
        for s in &p.spans {
            let trimmed_len = s.text.trim().chars().count();
            if trimmed_len == 0 {
                continue;
            }
            let bucket = (s.font_size * 2.0).round() as i32;
            *weights.entry(bucket).or_insert(0) += trimmed_len;
        }
    }

    weights
        .into_iter()
        .max_by_key(|&(_, w)| w)
        .map(|(bucket, _)| (bucket as f32) / 2.0)
        .unwrap_or(11.0)
        .max(6.0)
}

fn group_spans_into_lines(spans: &[TextSpan]) -> Vec<Line> {
    let mut sorted = spans.to_vec();
    sorted.sort_by(|a, b| {
        b.y.partial_cmp(&a.y)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal))
    });

    let mut groups: Vec<Vec<TextSpan>> = Vec::new();
    for span in sorted {
        if span.text.is_empty() {
            continue;
        }
        let tol = (span.font_size * 0.35).max(2.5);
        if let Some(last_group) = groups.last_mut() {
            let ref_y = last_group[0].y;
            if (ref_y - span.y).abs() <= tol {
                last_group.push(span);
                continue;
            }
        }
        groups.push(vec![span]);
    }

    groups
        .into_iter()
        .filter_map(|mut g| {
            g.sort_by(|a, b| a.x.partial_cmp(&b.x).unwrap_or(std::cmp::Ordering::Equal));
            let text = join_line_spans(&g);
            if text.trim().is_empty() {
                return None;
            }

            let y = g[0].y;
            let x_min = g[0].x;
            let total_chars: usize = g.iter().map(|s| s.text.trim().len().max(1)).sum();
            let weighted_size: f32 = g
                .iter()
                .map(|s| s.font_size * (s.text.trim().len().max(1) as f32))
                .sum::<f32>()
                / (total_chars as f32);

            let bold_chars: usize = g
                .iter()
                .filter(|s| s.is_bold)
                .map(|s| s.text.trim().len())
                .sum();
            let mono_chars: usize = g
                .iter()
                .filter(|s| s.is_monospace)
                .map(|s| s.text.trim().len())
                .sum();
            let raw_chars = text.trim().len().max(1);

            Some(Line {
                y,
                x_min,
                font_size: weighted_size,
                is_bold: bold_chars * 2 >= raw_chars,
                is_monospace: mono_chars * 2 >= raw_chars,
                text,
                spans: g,
            })
        })
        .collect()
}

fn join_line_spans(spans: &[TextSpan]) -> String {
    let mut out = String::new();
    let mut prev_end_x: Option<f32> = None;

    for s in spans {
        if let Some(px) = prev_end_x {
            let gap = s.x - px;
            if gap > s.font_size * 0.22 && !out.ends_with(' ') && !s.text.starts_with(' ') {
                out.push(' ');
            }
        }
        out.push_str(&s.text);
        let est_w = (s.text.chars().count() as f32) * s.font_size * 0.48;
        prev_end_x = Some(s.x + est_w);
    }

    out.trim().to_string()
}

fn render_page_lines(
    lines: &[Line],
    links: &[LinkAnnot],
    body_size: f32,
    options: &ConversionOptions,
    stats: &mut DocumentStats,
) -> String {
    let mut blocks: Vec<String> = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let line = &lines[i];

        // 1. Monospace code block
        if line.is_monospace {
            let mut code_lines = vec![line.text.clone()];
            i += 1;
            while i < lines.len() && lines[i].is_monospace {
                code_lines.push(lines[i].text.clone());
                i += 1;
            }
            blocks.push(format!("```\n{}\n```", code_lines.join("\n")));
            continue;
        }

        // 2. GFM Table detection
        if options.detect_tables {
            if let Some((table_md, consumed)) = try_parse_table(&lines[i..]) {
                blocks.push(table_md);
                stats.table_count += 1;
                i += consumed;
                continue;
            }
        }

        // 3. Headings
        if options.detect_headings {
            let has_gap_after = i + 1 >= lines.len()
                || (line.y - lines[i + 1].y) > line.font_size * 1.45;
            let prev_same_size_body = i > 0
                && (lines[i - 1].y - line.y) <= line.font_size * 1.5
                && (lines[i - 1].font_size - line.font_size).abs() <= 0.6;
            let next_same_size_body = i + 1 < lines.len()
                && (line.y - lines[i + 1].y) <= line.font_size * 1.5
                && (lines[i + 1].font_size - line.font_size).abs() <= 0.6;
            if let Some(level) = classify_heading(
                line,
                body_size,
                has_gap_after,
                prev_same_size_body,
                next_same_size_body,
            ) {
                let prefix = "#".repeat(level);
                let text = apply_links(&line.text, line, links);
                blocks.push(format!("{prefix} {text}"));
                stats.heading_count += 1;
                i += 1;
                continue;
            }
        }

        // 4. List items
        if let Some(list_item) = parse_list_line(&line.text) {
            let mut list_block = vec![apply_links(&list_item, line, links)];
            i += 1;
            while i < lines.len() {
                if let Some(next_item) = parse_list_line(&lines[i].text) {
                    list_block.push(apply_links(&next_item, &lines[i], links));
                    i += 1;
                } else {
                    break;
                }
            }
            blocks.push(list_block.join("\n"));
            continue;
        }

        // 5. Paragraph merging
        let mut para = apply_links(&line.text, line, links);
        let mut prev_y = line.y;
        let mut prev_size = line.font_size;
        i += 1;

        while i < lines.len() {
            let next = &lines[i];
            let gap = prev_y - next.y;
            let is_large_gap = gap > prev_size * 1.55;
            let is_next_special = next.is_monospace
                || parse_list_line(&next.text).is_some()
                || (options.detect_headings
                    && classify_heading(next, body_size, false, true, false).is_some());

            if is_large_gap || is_next_special {
                break;
            }

            let next_text = apply_links(&next.text, next, links);
            if options.dehyphenate && para.ends_with('-') && !para.ends_with("--") {
                para.pop();
                para.push_str(&next_text);
            } else {
                para.push(' ');
                para.push_str(&next_text);
            }
            prev_y = next.y;
            prev_size = next.font_size;
            i += 1;
        }

        blocks.push(para);
    }

    blocks.join("\n\n")
}

fn classify_heading(
    line: &Line,
    body_size: f32,
    has_gap_after: bool,
    prev_same_size_body: bool,
    next_same_size_body: bool,
) -> Option<usize> {
    let trimmed = line.text.trim();
    if trimmed.is_empty() || trimmed.len() > 120 {
        return None;
    }
    if trimmed.ends_with(',') || trimmed.ends_with(';') {
        return None;
    }

    let ref_body = body_size.max(10.0);
    let is_all_caps = trimmed.chars().any(|c| c.is_alphabetic())
        && trimmed
            .chars()
            .filter(|c| c.is_alphabetic())
            .all(|c| c.is_uppercase());

    if (prev_same_size_body || next_same_size_body) && !line.is_bold && !is_all_caps {
        return None;
    }

    if line.font_size >= ref_body * 1.5 {
        return Some(1);
    }
    if line.font_size >= ref_body * 1.25 {
        return Some(2);
    }
    if line.font_size >= ref_body * 1.12 {
        return Some(3);
    }
    if (line.is_bold || is_all_caps)
        && has_gap_after
        && trimmed.len() < 95
        && !trimmed.ends_with('.')
        && !trimmed.ends_with(',')
    {
        if is_all_caps || line.font_size >= ref_body * 1.1 {
            return Some(2);
        }
        return Some(3);
    }
    None
}

fn parse_list_line(text: &str) -> Option<String> {
    let t = text.trim();
    for bullet in ["• ", "● ", "◦ ", "▪ ", "- ", "* ", "– "] {
        if let Some(rest) = t.strip_prefix(bullet) {
            return Some(format!("- {}", rest.trim()));
        }
    }
    // Numbered list: "1. item" or "1) item"
    let mut digits_end = 0;
    for (idx, ch) in t.char_indices() {
        if ch.is_ascii_digit() {
            digits_end = idx + ch.len_utf8();
        } else {
            break;
        }
    }
    if digits_end > 0 {
        let rest = &t[digits_end..];
        if let Some(after) = rest.strip_prefix(". ").or_else(|| rest.strip_prefix(") ")) {
            return Some(format!("{}. {}", &t[..digits_end], after.trim()));
        }
    }
    None
}

fn split_table_cells(line: &Line) -> Vec<String> {
    let mut cells = Vec::new();
    let mut current = String::new();
    let mut prev_end: Option<f32> = None;

    for s in &line.spans {
        let gap_threshold = s.font_size * 1.4;
        if let Some(pe) = prev_end {
            if s.x - pe > gap_threshold && !current.trim().is_empty() {
                cells.push(current.trim().to_string());
                current.clear();
            } else if s.x - pe > s.font_size * 0.22 && !current.ends_with(' ') {
                current.push(' ');
            }
        }
        current.push_str(&s.text);
        let est_w = (s.text.chars().count() as f32) * s.font_size * 0.48;
        prev_end = Some(s.x + est_w);
    }

    if !current.trim().is_empty() {
        cells.push(current.trim().to_string());
    }
    cells
}

fn try_parse_table(slice: &[Line]) -> Option<(String, usize)> {
    if slice.len() < 2 {
        return None;
    }

    let first_cells = split_table_cells(&slice[0]);
    if first_cells.len() < 2 {
        return None;
    }
    let col_count = first_cells.len();

    let mut rows = vec![first_cells];
    let mut idx = 1;
    while idx < slice.len() {
        if (slice[idx - 1].y - slice[idx].y) > slice[idx - 1].font_size * 2.2 {
            break;
        }
        let cells = split_table_cells(&slice[idx]);
        if cells.len() != col_count {
            break;
        }
        rows.push(cells);
        idx += 1;
    }

    if rows.len() < 2 {
        return None;
    }

    let mut md = String::new();
    md.push_str("| ");
    md.push_str(&rows[0].join(" | "));
    md.push_str(" |\n| ");
    md.push_str(&vec!["---"; col_count].join(" | "));
    md.push_str(" |");

    for row in &rows[1..] {
        md.push_str("\n| ");
        md.push_str(&row.join(" | "));
        md.push_str(" |");
    }

    Some((md, rows.len()))
}

fn apply_links(text: &str, line: &Line, links: &[LinkAnnot]) -> String {
    if links.is_empty() {
        return text.to_string();
    }
    let mut matched = Vec::new();
    for link in links {
        let [lx1, ly1, lx2, ly2] = link.rect;
        let y_overlap = line.y >= (ly1 - 6.0) && line.y <= (ly2 + 6.0);
        let x_overlap = line.x_min <= (lx2 + 12.0) && (line.x_min + 300.0) >= (lx1 - 12.0);
        if y_overlap && x_overlap && !matched.contains(&link.uri) {
            matched.push(link.uri.clone());
        }
    }
    if matched.is_empty() {
        text.to_string()
    } else if matched.len() == 1 && !text.contains("](") {
        let safe_uri = sanitize_markdown_uri(&matched[0]);
        format!("[{text}]({safe_uri})")
    } else {
        text.to_string()
    }
}

fn sanitize_markdown_uri(uri: &str) -> String {
    let mut out = String::with_capacity(uri.len());
    for ch in uri.trim().chars() {
        match ch {
            '(' => out.push_str("%28"),
            ')' => out.push_str("%29"),
            ' ' => out.push_str("%20"),
            '\r' | '\n' => {}
            _ => out.push(ch),
        }
    }
    out
}
