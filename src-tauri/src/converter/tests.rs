// SPDX-License-Identifier: AGPL-3.0-or-later

use super::*;
use lopdf::content::{Content, Operation};
use lopdf::{dictionary, Document, Object, Stream};
use std::path::PathBuf;
use std::time::Instant;

fn build_synthetic_pdf() -> Document {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();

    let font_sans_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
    });
    let font_mono_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Courier",
    });

    // 2x2 RGB FlateDecode image (12 bytes raw)
    let raw_rgb = vec![255u8, 0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 0];
    let mut img_stream = Stream::new(
        dictionary! {
            "Type" => "XObject",
            "Subtype" => "Image",
            "Width" => 2,
            "Height" => 2,
            "ColorSpace" => "DeviceRGB",
            "BitsPerComponent" => 8,
        },
        raw_rgb,
    );
    let _ = img_stream.compress();
    let img_id = doc.add_object(img_stream);

    let resources_id = doc.add_object(dictionary! {
        "Font" => dictionary! {
            "F1" => font_sans_id,
            "F2" => font_mono_id,
        },
        "XObject" => dictionary! {
            "Im1" => img_id,
        },
    });

    let content = Content {
        operations: vec![
            Operation::new("BT", vec![]),
            Operation::new("Tf", vec!["F1".into(), 24.into()]),
            Operation::new("Tm", vec![1.into(), 0.into(), 0.into(), 1.into(), 72.into(), 740.into()]),
            Operation::new("Tj", vec![Object::string_literal("Document Title")]),
            Operation::new("Tf", vec!["F1".into(), 16.into()]),
            Operation::new("Tm", vec![1.into(), 0.into(), 0.into(), 1.into(), 72.into(), 700.into()]),
            Operation::new("Tj", vec![Object::string_literal("Overview Section")]),
            Operation::new("Tf", vec!["F1".into(), 11.into()]),
            Operation::new("Tm", vec![1.into(), 0.into(), 0.into(), 1.into(), 72.into(), 670.into()]),
            Operation::new("Tj", vec![Object::string_literal("This is a hyphen-")]),
            Operation::new("Tm", vec![1.into(), 0.into(), 0.into(), 1.into(), 72.into(), 656.into()]),
            Operation::new("Tj", vec![Object::string_literal("ated paragraph.")]),
            Operation::new("Tm", vec![1.into(), 0.into(), 0.into(), 1.into(), 72.into(), 625.into()]),
            Operation::new("Tj", vec![Object::string_literal("- First bullet")]),
            Operation::new("Tm", vec![1.into(), 0.into(), 0.into(), 1.into(), 72.into(), 610.into()]),
            Operation::new("Tj", vec![Object::string_literal("- Second bullet")]),
            Operation::new("Tf", vec!["F2".into(), 10.into()]),
            Operation::new("Tm", vec![1.into(), 0.into(), 0.into(), 1.into(), 72.into(), 580.into()]),
            Operation::new("Tj", vec![Object::string_literal("let x = 42;")]),
            Operation::new("Tf", vec!["F1".into(), 11.into()]),
            Operation::new("Tm", vec![1.into(), 0.into(), 0.into(), 1.into(), 72.into(), 540.into()]),
            Operation::new("Tj", vec![Object::string_literal("Name")]),
            Operation::new("Tm", vec![1.into(), 0.into(), 0.into(), 1.into(), 220.into(), 540.into()]),
            Operation::new("Tj", vec![Object::string_literal("Value")]),
            Operation::new("Tm", vec![1.into(), 0.into(), 0.into(), 1.into(), 72.into(), 525.into()]),
            Operation::new("Tj", vec![Object::string_literal("Rust")]),
            Operation::new("Tm", vec![1.into(), 0.into(), 0.into(), 1.into(), 220.into(), 525.into()]),
            Operation::new("Tj", vec![Object::string_literal("Fast")]),
            Operation::new("ET", vec![]),
        ],
    };

    let content_id = doc.add_object(Stream::new(dictionary! {}, content.encode().unwrap()));

    let page_id = doc.add_object(dictionary! {
        "Type" => "Page",
        "Parent" => pages_id,
        "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
        "Resources" => resources_id,
        "Contents" => content_id,
    });

    let pages = dictionary! {
        "Type" => "Pages",
        "Kids" => vec![page_id.into()],
        "Count" => 1,
    };
    doc.objects.insert(pages_id, Object::Dictionary(pages));

    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    let info_id = doc.add_object(dictionary! {
        "Title" => Object::string_literal("Folio Test PDF"),
    });

    doc.trailer.set("Root", catalog_id);
    doc.trailer.set("Info", info_id);
    doc
}

#[test]
fn test_parse_page_range() {
    assert_eq!(parse_page_range("1-3, 5", 6).unwrap(), vec![1, 2, 3, 5]);
    assert_eq!(parse_page_range("", 3).unwrap(), vec![1, 2, 3]);
    assert!(parse_page_range("0-2", 5).is_err());
    assert!(parse_page_range("1-10", 5).is_err());
}

#[test]
fn test_structured_conversion() {
    let doc = build_synthetic_pdf();
    let options = ConversionOptions::default();
    let result = convert_loaded_document(
        &doc,
        &PathBuf::from("sample.pdf"),
        &options,
        Instant::now(),
    )
    .expect("conversion should succeed");

    assert!(result.markdown.contains("title: \"Folio Test PDF\""));
    assert!(result.markdown.contains("# Document Title"));
    assert!(result.markdown.contains("## Overview Section"));
    assert!(result.markdown.contains("This is a hyphenated paragraph."));
    assert!(result.markdown.contains("- First bullet\n- Second bullet"));
    assert!(result.markdown.contains("```\nlet x = 42;\n```"));
    assert!(result.markdown.contains("| Name | Value |\n| --- | --- |\n| Rust | Fast |"));
    assert_eq!(result.images.len(), 1);
    assert_eq!(result.images[0].mime_type, "image/png");
    assert!(result.markdown.contains("![Image (Page 1)](./sample_assets/page_1_img_1.png)"));
}

#[test]
fn test_sanitize_trailing_html_after_eof() {
    let mut doc = build_synthetic_pdf();
    let mut pdf_bytes = Vec::new();
    doc.save_to(&mut pdf_bytes).unwrap();
    pdf_bytes.extend_from_slice(b"\r\n<html><body><form>junk</form></body></html>");

    let (sanitized, warnings) = sanitize_pdf_bytes(&pdf_bytes);
    assert_eq!(warnings.len(), 1);
    assert!(warnings[0].contains("%%EOF"));

    let reloaded = Document::load_mem(&sanitized).expect("sanitized PDF should load");
    let result = convert_loaded_document(
        &reloaded,
        &PathBuf::from("trailing.pdf"),
        &ConversionOptions::default(),
        Instant::now(),
    )
    .expect("conversion should succeed");
    assert!(result.markdown.contains("# Document Title"));
}

#[test]
fn test_custom_tounicode_cmap_turkish() {
    let cmap_bytes = br#"
/CIDInit /ProcSet findresource begin 12 dict begin begincmap
1 begincodespacerange
<0003><00FA>
endcodespacerange
2 beginbfrange
<0003> <005D> <0020>
<00F9> <00FA> <015E>
endbfrange
9 beginbfchar
<0067> <00D6>
<0068> <00DC>
<006F> <00E7>
<007C> <00F6>
<0081> <00FC>
<00B1> <2013>
<00D5> <0131>
<00F7> <011F>
<00F8> <0130>
endbfchar
endcmap
"#;
    let cmap = parser::parse_to_unicode_cmap(cmap_bytes).expect("CMap should parse");
    // "Türkiye" = T(0x0037) ü(0x0081) r(0x0055) k(0x004E) i(0x004C) y(0x005C) e(0x0048)
    let bytes = [
        0x00, 0x37, 0x00, 0x81, 0x00, 0x55, 0x00, 0x4E, 0x00, 0x4C, 0x00, 0x5C, 0x00, 0x48,
        0x00, 0x03, // space
        0x00, 0xF9, 0x00, 0xFA, // Ş ş
        0x00, 0xF7, 0x00, 0xD5, // ğ ı
        0x00, 0xF8, // İ
    ];
    assert_eq!(cmap.decode(&bytes), "Türkiye Şşğıİ");
}

#[test]
fn test_cmap_non_ascii_hex_does_not_panic() {
    let mut cmap_bytes = Vec::new();
    cmap_bytes.extend_from_slice(b"beginbfchar\n<01> <");
    cmap_bytes.push(0xFF);
    cmap_bytes.extend_from_slice(b">\nendbfchar\nbeginbfrange\n<02> <03> <0\xC3\xA9>\nendbfrange\n");
    // Should not panic on non-ASCII bytes inside hex tokens
    let _ = parser::parse_to_unicode_cmap(&cmap_bytes);
}

#[test]
fn test_cmap_huge_bfrange_is_bounded() {
    let cmap_bytes = br#"
beginbfrange
<00000000> <FFFFFFFF> <0041>
endbfrange
beginbfchar
<01> <0042>
endbfchar
"#;
    let cmap = parser::parse_to_unicode_cmap(cmap_bytes).expect("valid bfchar should still parse");
    assert_eq!(cmap.decode(&[0x01]), "B");
}

#[test]
fn test_flate_bomb_is_rejected() {
    use flate2::write::ZlibEncoder;
    use flate2::Compression;
    use std::io::Write;

    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::best());
    encoder.write_all(&vec![b'A'; 1024 * 128]).unwrap();
    let compressed = encoder.finish().unwrap();

    assert!(decompress_flate_bounded(&compressed, 1024).is_none());
    let ok = decompress_flate_bounded(&compressed, 1024 * 128).expect("within limit should succeed");
    assert_eq!(ok.len(), 1024 * 128);
}

#[test]
fn test_image_huge_dimensions_do_not_overflow() {
    let mut doc = build_synthetic_pdf();
    let bomb_img = Stream::new(
        dictionary! {
            "Type" => "XObject",
            "Subtype" => "Image",
            "Width" => 4_000_000_000i64,
            "Height" => 4_000_000_000i64,
            "ColorSpace" => "DeviceRGB",
            "BitsPerComponent" => 8,
        },
        vec![0u8; 16],
    );
    let bomb_id = doc.add_object(bomb_img);

    // Attach to first page's Resources/XObject
    let page_id = *doc.get_pages().values().next().unwrap();
    let res_id = doc.get_dictionary(page_id).unwrap().get(b"Resources").unwrap().as_reference().unwrap();
    let res_dict = doc.get_object_mut(res_id).unwrap().as_dict_mut().unwrap();
    let xobj_dict = res_dict.get_mut(b"XObject").unwrap().as_dict_mut().unwrap();
    xobj_dict.set("ImBomb", bomb_id);

    let result = convert_loaded_document(
        &doc,
        &PathBuf::from("overflow.pdf"),
        &ConversionOptions::default(),
        Instant::now(),
    )
    .expect("oversized image should be skipped safely");
    assert!(result.warnings.iter().any(|w| w.contains("oversized dimensions")));
}

#[test]
fn test_uri_scheme_filtering_and_escaping() {
    assert!(!parser::is_allowed_link_uri("javascript:alert(1)"));
    assert!(!parser::is_allowed_link_uri("file:///C:/Windows/win.ini"));
    assert!(parser::is_allowed_link_uri("https://example.com/path(a)"));
    assert!(parser::is_allowed_link_uri("mailto:user@example.com"));

    let mut doc = build_synthetic_pdf();
    let bad_link = doc.add_object(dictionary! {
        "Type" => "Annot",
        "Subtype" => "Link",
        "Rect" => vec![70.into(), 695.into(), 260.into(), 715.into()],
        "A" => dictionary! { "S" => "URI", "URI" => Object::string_literal("javascript:alert(1)") },
    });
    let good_link = doc.add_object(dictionary! {
        "Type" => "Annot",
        "Subtype" => "Link",
        "Rect" => vec![70.into(), 735.into(), 260.into(), 755.into()],
        "A" => dictionary! { "S" => "URI", "URI" => Object::string_literal("https://example.com/a(b) c") },
    });
    let page_id = *doc.get_pages().values().next().unwrap();
    doc.get_object_mut(page_id)
        .unwrap()
        .as_dict_mut()
        .unwrap()
        .set("Annots", vec![bad_link.into(), good_link.into()]);

    let result = convert_loaded_document(
        &doc,
        &PathBuf::from("links.pdf"),
        &ConversionOptions::default(),
        Instant::now(),
    )
    .unwrap();
    assert!(!result.markdown.contains("javascript:"));
    assert!(result.markdown.contains("https://example.com/a%28b%29%20c"));
}

#[test]
fn test_yaml_frontmatter_escapes_newlines() {
    let mut doc = build_synthetic_pdf();
    let info_id = doc.trailer.get(b"Info").unwrap().as_reference().unwrap();
    doc.get_object_mut(info_id)
        .unwrap()
        .as_dict_mut()
        .unwrap()
        .set("Title", Object::string_literal("Evil\n---\nInjected: true"));

    let result = convert_loaded_document(
        &doc,
        &PathBuf::from("yaml.pdf"),
        &ConversionOptions::default(),
        Instant::now(),
    )
    .unwrap();
    assert!(result.markdown.contains("title: \"Evil\\n---\\nInjected: true\""));
}
