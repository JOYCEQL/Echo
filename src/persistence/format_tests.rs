use super::*;

fn sample() -> Note {
    import_markdown("# 示例\n\n正文", "codec", "工作", "示例").unwrap()
}

fn edit_item(kind: DocBlockKind, replacement: &str) -> Note {
    let mut note = sample();
    let doc = note.doc.as_mut().unwrap();
    doc.blocks.clear();
    let mut item = doc.new_block(kind, "original");
    item.align = DocAlign::Right;
    item.folded = true;
    item.bg = Some("yellow".into());
    let id = item.id;
    let written = block_body(&item);
    doc.blocks.push(item);
    let rest = doc.new_block(DocBlockKind::Text, "后文");
    let rest_id = rest.id;
    doc.blocks.push(rest);
    let (md, _) = encode(&note).unwrap();
    let updated = decode(&md.replacen(&written, replacement, 1), None).unwrap();
    let doc = updated.doc.as_ref().unwrap();
    let first = &doc.blocks[0];
    assert_eq!(first.id, id);
    assert!(first.folded);
    assert_eq!(first.align, DocAlign::Right);
    assert_eq!(first.bg.as_deref(), Some("yellow"));
    assert_eq!(doc.blocks.last().unwrap().id, rest_id);
    let (md, _) = encode(&updated).unwrap();
    assert_eq!(decode(&md, None).unwrap(), updated);
    updated
}

#[test]
fn removing_a_checkbox_before_a_link_preserves_the_list_item_and_link() {
    let note = edit_item(
        DocBlockKind::Todo { done: true },
        "- [参考资料](https://example.com/guide)",
    );
    let doc = note.doc.unwrap();
    assert_eq!(doc.blocks[0].kind, DocBlockKind::Bullet);
    assert_eq!(doc.blocks[0].text.text, "参考资料");
    assert_eq!(
        doc.blocks[0].text.runs[0].marks.link.as_deref(),
        Some("https://example.com/guide")
    );
}

#[test]
fn added_markdown_list_rows_keep_their_order_depth_and_distinct_ids() {
    let note = edit_item(
        DocBlockKind::Bullet,
        "- 第一项\n  - 子项\n- [x] 第二项\n- **第三项**\n\n普通正文",
    );
    let doc = note.doc.unwrap();
    assert_eq!(
        doc.blocks
            .iter()
            .map(|b| b.text.text.as_str())
            .collect::<Vec<_>>(),
        ["第一项", "第二项", "第三项", "普通正文", "后文"]
    );
    assert_eq!(doc.blocks[0].children[0].text.text, "子项");
    assert_eq!(doc.blocks[1].kind, DocBlockKind::Todo { done: true });
    assert!(doc.blocks[2].text.runs[0].marks.bold);
    let mut ids = std::collections::HashSet::new();
    for b in doc.blocks.iter().chain(&doc.blocks[0].children) {
        assert!(b.id < doc.next_id && ids.insert(b.id));
    }
}

#[test]
fn external_list_marker_edits_keep_the_number_and_text() {
    for (kind, text) in [
        (DocBlockKind::Bullet, "+ 带符号"),
        (DocBlockKind::Ordered { start: Some(1) }, "8) 带符号"),
    ] {
        let note = edit_item(kind, text);
        let doc = note.doc.unwrap();
        assert_eq!(doc.blocks[0].text.text, "带符号");
        if text.starts_with('8') {
            assert_eq!(doc.blocks[0].kind, DocBlockKind::Ordered { start: Some(8) });
        } else {
            assert_eq!(doc.blocks[0].kind, DocBlockKind::Bullet);
        }
    }
}

#[test]
#[ignore = "release timing for Markdown round trips and exact output comparisons"]
fn profile_note_codec() {
    use std::{
        hash::{DefaultHasher, Hash, Hasher},
        time::Instant,
    };
    for (case, count) in [
        ("plain", 10000),
        ("mixed", 10000),
        ("unique", 10000),
        ("code", 3000),
    ] {
        let mut note = sample();
        let doc = note.doc.as_mut().unwrap();
        doc.blocks.clear();
        for i in 0..count {
            let block=match case {
                "plain"=>doc.new_block(DocBlockKind::Text,"长文末尾连续输入测试".repeat(10)),
                "mixed"=>{
                    let kind=match i%10 {
                        1=>DocBlockKind::Heading {level:2},
                        2=>DocBlockKind::Todo {done:false},
                        3=>DocBlockKind::Bullet,
                        _=>DocBlockKind::Text,
                    };
                    let mut row=doc.new_block(kind,"记录 2026-12-20 的想法。Notes & plans: 继续写，检查标点、选区和格式。".repeat(2));
                    if i%5==0 {row.text.push("重要",TextMarks{bold:true,..Default::default()});}
                    row
                }
                "unique"=>doc.new_block(DocBlockKind::Text,format!("第 {i} 行。July 4, 2026 — notes: Hello! 中文 / русский / 🚲 / é. 总计 {i} 项。")),
                "code"=>doc.new_block(DocBlockKind::Code {lang:"rust".into(),wrap:true},format!("let x = {i};\n// <!-- echo-block {{}} -->")),
                _=>unreachable!(),
            };
            doc.blocks.push(block);
        }
        let start = Instant::now();
        let (md, layout) = encode(&note).unwrap();
        let encoded = start.elapsed().as_secs_f64() * 1000.;
        let start = Instant::now();
        let loaded = decode(&md, layout.as_deref()).unwrap();
        let decoded = start.elapsed().as_secs_f64() * 1000.;
        assert_eq!(loaded, note);
        let mut hasher = DefaultHasher::new();
        md.hash(&mut hasher);
        println!(
            "CODEC {case} count={count} bytes={} fingerprint={} encode_ms={encoded:.4} decode_ms={decoded:.4}",
            md.len(),
            hasher.finish()
        );
    }
}

#[test]
fn escaped_lines_agree_with_full_markdown_and_html_parsing() {
    let punctuation: Vec<char> = (0u8..=127)
        .filter(u8::is_ascii_punctuation)
        .map(char::from)
        .collect();
    for &a in &punctuation {
        for &b in &punctuation {
            for value in [
                format!("{a}{b}"),
                format!("中文{a}👩‍🚀e\u{301}{b}العربية"),
                format!("1{a}  {b} word"),
            ] {
                let encoded = inline_text(&value);
                let parsed = rich_from_events(Parser::new_ext(&encoded, options())).unwrap();
                assert_eq!(parsed, RichText::plain(&value), "{encoded:?}");
                assert_eq!(plain_markdown(&encoded), Some(parsed), "{encoded:?}");
            }
        }
    }
    for markup in [
        "",
        "# 标题",
        "\\word",
        "a\tb",
        "a\r\nb",
        " leading",
        "trailing ",
        "&#32;",
        "&apos;",
        "&lt;b&gt;x&lt;/b&gt;",
        "1. foo",
        "- [x] a",
        "*重点*",
        "<a>link</a>",
        "[name](url)",
        "\u{feff}BOM",
        "abc\u{0}",
        "[x]",
    ] {
        assert!(plain_markdown(markup).is_none(), "{markup:?}");
    }
}

#[test]
fn presentation_metadata_preserves_v1_bytes_without_embedded_body() {
    let mut doc = DocDocument::empty();
    for kind in [
        DocBlockKind::Text,
        DocBlockKind::Heading { level: 4 },
        DocBlockKind::Quote,
        DocBlockKind::Bullet,
        DocBlockKind::Todo { done: false },
        DocBlockKind::Ordered { start: None },
        DocBlockKind::Code {
            lang: "c++-例子".into(),
            wrap: false,
        },
        DocBlockKind::Callout {
            emoji: "🍵".into(),
            palette: "blue-green".into(),
        },
        DocBlockKind::Divider,
        DocBlockKind::Image {
            src: String::new(),
            caption: String::new(),
            width: Some(239.1),
        },
        DocBlockKind::Table(TableData {
            rows: Vec::new(),
            widths: vec![95.2, 160.],
            align: vec![0, 1],
        }),
    ] {
        for folded in [true, false] {
            let mut row = doc.new_block(kind.clone(), "Body not in JSON");
            row.align = DocAlign::Center;
            row.folded = folded;
            row.bg = folded.then(|| "a-->b中文<c".to_string());
            row.children
                .push(doc.new_block(DocBlockKind::Text, "nested"));
            let mut value = serde_json::to_value(&row).unwrap();
            value["text"] = serde_json::json!({"text":"","runs":[]});
            value["children"] = serde_json::json!([]);
            let expected = json_comment(
                BLOCK,
                &BlockMeta {
                    depth: 2,
                    prefix: ">     ".into(),
                    block: value,
                },
            )
            .unwrap();
            let mut md = String::new();
            write_blocks(&[row], 2, ">     ", &mut md).unwrap();
            assert!(md.starts_with(&format!(">     {expected}")), "{kind:?}");
        }
    }
}

#[test]
fn long_sections_preserve_children_and_append_external_edits_in_source_order() {
    let mut note = sample();
    let doc = note.doc.as_mut().unwrap();
    doc.blocks.clear();
    for i in 0..8200 {
        let mut block = doc.new_block(DocBlockKind::Text, format!("第{i}段"));
        if matches!(i, 2047 | 4094 | 6141 | 8188) {
            block
                .children
                .push(doc.new_block(DocBlockKind::Bullet, format!("子段{i}")));
        }
        doc.blocks.push(block);
    }
    let (md, _) = encode(&note).unwrap();
    assert_eq!(decode(&md, None).unwrap(), note);
    let changed = md
        .replace("第3000段\n", "第3000段\n\n新段落\n")
        .replace("第7000段\n", "- [x] 完成\n- 第二项\n");
    let round = decode(&changed, None).unwrap();
    let doc = round.doc.as_ref().unwrap();
    assert_eq!(doc.blocks[3001].text.text, "新段落");
    assert_eq!(doc.blocks[7001].kind, DocBlockKind::Todo { done: true });
    assert_eq!(doc.blocks[7002].text.text, "第二项");
    assert_eq!(doc.blocks[8190].children[0].text.text, "子段8188");
    assert_eq!(doc.blocks.len(), 8202);
    assert_eq!(decode(&encode(&round).unwrap().0, None).unwrap(), round);
    let invalid = md.replace("第7000段\n", "<span>unclosed\n");
    assert!(decode(&invalid, None).is_err());
}
