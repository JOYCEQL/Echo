//! Decode independent Markdown sections. Only the caller attaches children
//! and allocates new IDs, in source order, including across group boundaries.
use super::*;

struct Row {
    depth: usize,
    block: DocBlock,
    changed: Option<String>,
    tail: String,
}

impl Row {
    fn parse(&(json, source): &(&str, &str)) -> Result<Self, String> {
        let meta: BlockMeta<DocBlock> = serde_json::from_str(json).map_err(|e| e.to_string())?;
        let normalized = normalize_block_source(source, &meta.prefix)?;
        let mut block = meta.block;
        let (changed, tail) = if block.kind == DocBlockKind::Text
            && let Some(text) = plain_markdown(&normalized)
        {
            block.text = text;
            (None, String::new())
        } else {
            let (end, kind) = primary_block(&normalized);
            let (first, tail) = normalized.split_at(end);
            let same_kind = decode_block(first, kind, &mut block)?;
            (
                (!same_kind).then(|| first.to_owned()),
                if tail.trim().is_empty() {
                    String::new()
                } else {
                    tail.to_owned()
                },
            )
        };
        Ok(Self {
            depth: meta.depth,
            block,
            changed,
            tail,
        })
    }

    fn attach(self, doc: &mut DocDocument) -> Result<(), String> {
        let Self {
            depth,
            block,
            changed,
            tail,
        } = self;
        doc.next_id = doc
            .next_id
            .max(block.id.checked_add(1).ok_or("Invalid block ID")?);
        if let Some(source) = changed {
            // The original annotation belongs to the first replacement. New
            // siblings and descendants cannot reuse the next annotated ID.
            let mut items = parse_standard(&source, &mut doc.next_id)?.into_iter();
            let mut first = items.next().ok_or("Missing Markdown block after edit")?;
            first.id = block.id;
            first.align = block.align;
            first.bg = block.bg;
            first.folded = block.folded;
            append_at(&mut doc.blocks, depth, first)?;
            for sibling in items {
                append_at(&mut doc.blocks, depth, sibling)?;
            }
        } else {
            append_at(&mut doc.blocks, depth, block)?;
        }
        if !tail.is_empty() {
            for extra in parse_standard(&tail, &mut doc.next_id)? {
                append_at(&mut doc.blocks, depth, extra)?;
            }
        }
        Ok(())
    }
}

pub(super) fn read(parts: &[(&str, &str)], doc: &mut DocDocument) -> Result<(), String> {
    doc.blocks.reserve(parts.len());
    // Small notes need no threads. Limit both workers and the number of
    // decoded rows waiting to be attached for very large files.
    for group in parts.chunks(8192) {
        if group.len() < 2048 {
            for part in group {
                Row::parse(part)?.attach(doc)?;
            }
            continue;
        }
        std::thread::scope(|scope| -> Result<(), String> {
            let (first, rest) = group.split_at(group.len().div_ceil(4));
            let mut workers = Vec::with_capacity(3);
            for chunk in rest.chunks(first.len()) {
                workers.push(
                    std::thread::Builder::new()
                        .spawn_scoped(scope, move || {
                            chunk.iter().map(Row::parse).collect::<Result<Vec<_>, _>>()
                        })
                        .map_err(|e| e.to_string())?,
                );
            }
            for part in first {
                Row::parse(part)?.attach(doc)?;
            }
            for worker in workers {
                for row in worker.join().map_err(|_| "Markdown worker stopped")?? {
                    row.attach(doc)?;
                }
            }
            Ok(())
        })?;
    }
    Ok(())
}
