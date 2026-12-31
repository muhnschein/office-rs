// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::text::step::Spot;
use std::ops::Range;
use std::sync::Arc;
use wordcraft_engine::doc::{Block, Document, Path, Pos};

type Place<'a> = (&'a [u32], usize);

pub fn place_now(spot: &Spot, now: &Document) -> Option<Pos> {
    let Spot::Text(spot) = spot else {
        return None;
    };
    let at = &spot.at;
    let (then, new) = (spot.seen.story(at.story)?, now.story(at.story)?);
    let caret = (spot.caret.story == at.story).then_some((&spot.caret.path.0[..], spot.caret.off));
    let (path, off) = moved(then, new, caret, (&at.path.0, at.off))?;
    Some(now.clamp(&Pos::new(at.story, Path(path), off)))
}

fn moved(
    then: &[Arc<Block>],
    now: &[Arc<Block>],
    caret: Option<Place>,
    at: Place,
) -> Option<(Vec<u32>, usize)> {
    let (first, inner) = at.0.split_first()?;
    let index = *first as usize;
    let block = then.get(index)?;
    if let Some(kept) = now.iter().position(|other| Arc::ptr_eq(block, other)) {
        return Some((joined_path(&[kept], inner), at.1));
    }
    if let [row, cell, deeper @ ..] = inner {
        let place = [*row as usize, *cell as usize];
        let (then, now) = (cell_blocks(block, place)?, cell_blocks(now.get(index)?, place)?);
        let caret = caret.and_then(|(path, off)| Some((path.strip_prefix(&[*first, *row, *cell])?, off)));
        let (path, off) = moved(then, now, caret, (deeper, at.1))?;
        return Some((joined_path(&[index, place[0], place[1]], &path), off));
    }
    let (old, new) = changed(then, now);
    let caret = caret.and_then(|(path, off)| match path {
        [block] => Run::new(then, old.clone()).offset(*block as usize, off),
        _ => None,
    });
    let run = Run::new(now, new);
    let was = Run::new(then, old);
    let (block, off) = run.block_at(moved_in_text(
        &was.text,
        &run.text,
        caret,
        was.offset(index, at.1)?,
    ));
    Some((joined_path(&[block], &[]), off))
}

fn joined_path(start: &[usize], rest: &[u32]) -> Vec<u32> {
    let start = start.iter().map(|part| u32::try_from(*part).unwrap_or(u32::MAX));
    start.chain(rest.iter().copied()).collect()
}

fn cell_blocks(block: &Block, [row, cell]: [usize; 2]) -> Option<&[Arc<Block>]> {
    let table = block.as_table()?;
    Some(&table.rows.get(row)?.cells.get(cell)?.blocks)
}

fn changed(then: &[Arc<Block>], now: &[Arc<Block>]) -> (Range<usize>, Range<usize>) {
    let same = |(a, b): &(&Arc<Block>, &Arc<Block>)| Arc::ptr_eq(a, b);
    let head = then.iter().zip(now).take_while(same).count();
    let ends = then.iter().skip(head).rev().zip(now.iter().skip(head).rev());
    let tail = ends.take_while(same).count();
    (
        head..then.len().saturating_sub(tail),
        head..now.len().saturating_sub(tail),
    )
}

struct Run {
    text: String,
    first: usize,
    starts: Vec<usize>,
}

impl Run {
    fn new(blocks: &[Arc<Block>], range: Range<usize>) -> Self {
        let (mut text, mut starts) = (String::new(), Vec::new());
        for block in blocks.get(range.clone()).unwrap_or_default() {
            starts.push(text.len());
            text.push_str(block.as_para().map_or("", |paragraph| &paragraph.text));
            text.push('\r');
        }
        Self {
            text,
            first: range.start,
            starts,
        }
    }

    fn offset(&self, block: usize, off: usize) -> Option<usize> {
        self.starts.get(block.checked_sub(self.first)?)?.checked_add(off)
    }

    fn block_at(&self, offset: usize) -> (usize, usize) {
        let block = self
            .starts
            .partition_point(|start| *start <= offset)
            .saturating_sub(1);
        let start = self.starts.get(block).copied().unwrap_or(0);
        (self.first.saturating_add(block), offset.saturating_sub(start))
    }
}

fn shared<'a>(a: impl Iterator<Item = &'a u8>, b: impl Iterator<Item = &'a u8>) -> usize {
    a.zip(b).take_while(|(x, y)| x == y).count()
}

pub fn moved_in_text(then: &str, now: &str, caret: Option<usize>, at: usize) -> usize {
    let (then, now) = (then.as_bytes(), now.as_bytes());
    let shorter = then.len().min(now.len());
    let ends_alike = shared(then.iter().rev(), now.iter().rev());
    let after_caret = then.len().saturating_sub(caret.unwrap_or(0));
    let tail = ends_alike.min(after_caret);
    let head = shared(then.iter(), now.iter()).min(shorter.saturating_sub(tail));
    let tail = ends_alike.min(shorter.saturating_sub(head));
    let (old_tail, new_tail) = (then.len().saturating_sub(tail), now.len().saturating_sub(tail));
    if let Some(inside) = at.checked_sub(old_tail) {
        return new_tail.saturating_add(inside);
    }
    at.min(new_tail)
}
