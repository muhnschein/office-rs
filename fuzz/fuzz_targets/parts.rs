// SPDX-License-Identifier: LGPL-2.1-or-later
use std::io::{Cursor, Read, Write};
use std::ops::Range;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const MOST_PART_BYTES: u64 = 4 << 20;
const WINDOW: usize = 64;
const DEEPEST: usize = 4096;
const DEPTHS: usize = DEEPEST.ilog2() as usize + 1;
const VALUES: &[&str] = &[
    "",
    "0",
    "-1",
    "1",
    "NaN",
    "1e308",
    "-1e308",
    "0.0000001",
    "255",
    "65536",
    "1048576",
    "16384",
    "2147483647",
    "-2147483648",
    "4294967295",
    "9223372036854775807",
    "A1:XFD1048576",
    "\u{e9}\u{20ac}\u{1f600}",
];

type Parts = Vec<(String, Vec<u8>)>;

struct Dice(u64);

impl Dice {
    fn below(&mut self, end: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        usize::try_from(self.0 >> 16)
            .unwrap_or(0)
            .checked_rem(end)
            .unwrap_or(0)
    }
}

pub fn change(data: &mut [u8], size: usize, most: usize, seed: u32) -> usize {
    let mut dice = Dice((u64::from(seed) << 1 | 1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
    if dice.below(8) > 0 {
        let old = data.get(..size).unwrap_or_default();
        let new = change_a_part(old, &mut dice).unwrap_or_else(|| {
            let mut whole = old.to_vec();
            edit(&mut whole, &mut dice);
            whole
        });
        let room = data.get_mut(..new.len()).filter(|room| room.len() <= most);
        if let Some(room) = room {
            room.copy_from_slice(&new);
            return new.len();
        }
    }
    libfuzzer_sys::fuzzer_mutate(data, size, most)
}

fn change_a_part(package: &[u8], dice: &mut Dice) -> Option<Vec<u8>> {
    let mut parts = unpack(package)?;
    for _ in 0..=dice.below(3) {
        let chosen = dice.below(parts.len());
        let (_, bytes) = parts.get_mut(chosen)?;
        edit(bytes, dice);
    }
    pack(&parts)
}

fn unpack(package: &[u8]) -> Option<Parts> {
    let mut archive = ZipArchive::new(Cursor::new(package)).ok()?;
    let mut parts = Vec::new();
    for index in 0..archive.len() {
        let mut file = archive.by_index(index).ok()?;
        let mut bytes = Vec::new();
        (&mut file).take(MOST_PART_BYTES).read_to_end(&mut bytes).ok()?;
        parts.push((file.name().ok()?.into_owned(), bytes));
    }
    Some(parts)
}

fn pack(parts: &Parts) -> Option<Vec<u8>> {
    let quick = SimpleFileOptions::default().compression_level(Some(1));
    let mut out = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in parts {
        out.start_file(name.as_str(), quick).ok()?;
        out.write_all(bytes).ok()?;
    }
    Some(out.finish().ok()?.into_inner())
}

fn edit(bytes: &mut Vec<u8>, dice: &mut Dice) {
    let done = match dice.below(6) {
        0 | 1 => value(bytes, dice),
        2 => repeat(bytes, dice),
        3 => remove(bytes, dice),
        4 => nest(bytes, dice),
        _ => None,
    };
    if done.is_none() {
        scramble(bytes, dice);
    }
}

fn scramble(bytes: &mut Vec<u8>, dice: &mut Dice) {
    let start = dice.below(bytes.len());
    let rest = bytes.iter().skip(start);
    let mut window: Vec<u8> = rest.take(dice.below(WINDOW).saturating_add(1)).copied().collect();
    let size = window.len();
    let end = start.saturating_add(size);
    let most = size.saturating_add(WINDOW);
    window.resize(most, 0);
    let new = libfuzzer_sys::fuzzer_mutate(&mut window, size, most);
    window.truncate(new);
    bytes.splice(start..end, window);
}

fn value(bytes: &mut Vec<u8>, dice: &mut Dice) -> Option<()> {
    let old = quoted(bytes, dice)?;
    let new = if dice.below(3) == 0 {
        let other = quoted(bytes, dice)?;
        bytes.get(other)?.to_vec()
    } else {
        VALUES.get(dice.below(VALUES.len()))?.as_bytes().to_vec()
    };
    bytes.splice(old, new);
    Some(())
}

fn repeat(bytes: &mut Vec<u8>, dice: &mut Dice) -> Option<()> {
    let element = element(bytes, dice)?;
    let copies = 1_usize << dice.below(10);
    if element.len().saturating_mul(copies) as u64 > MOST_PART_BYTES {
        return None;
    }
    let copy = bytes.get(element.clone())?.repeat(copies);
    let at = element.end;
    bytes.splice(at..at, copy);
    Some(())
}

fn remove(bytes: &mut Vec<u8>, dice: &mut Dice) -> Option<()> {
    let element = element(bytes, dice)?;
    bytes.drain(element);
    Some(())
}

fn nest(bytes: &mut Vec<u8>, dice: &mut Dice) -> Option<()> {
    let element = element(bytes, dice)?;
    let inside = bytes.get(element.clone())?;
    let opening = inside.get(..=position(inside, 0, b">")?)?;
    let closing = inside.get(last_position(inside, b"</")?..)?;
    let deep = 1_usize << dice.below(DEPTHS);
    let around = opening.len().saturating_add(closing.len());
    if around.saturating_mul(deep) as u64 > MOST_PART_BYTES {
        return None;
    }
    let nested = [&opening.repeat(deep), inside, &closing.repeat(deep)].concat();
    bytes.splice(element, nested);
    Some(())
}

fn quoted(bytes: &[u8], dice: &mut Dice) -> Option<Range<usize>> {
    let from = dice.below(bytes.len());
    let start = position(bytes, from, b"=\"")?.checked_add(2)?;
    let end = position(bytes, start, b"\"")?;
    Some(start..end)
}

fn element(bytes: &[u8], dice: &mut Dice) -> Option<Range<usize>> {
    let from = dice.below(bytes.len());
    let start = position(bytes, from, b"<")?;
    let head = position(bytes, start, b">")?;
    let inside = bytes.get(start..head)?.strip_prefix(b"<")?;
    let name = inside.split(|byte| b" /".contains(byte)).next()?;
    if name.is_empty() {
        return None;
    }
    if inside.ends_with(b"/") {
        return Some(start..head.checked_add(1)?);
    }
    let closing = [b"</", name, b">"].concat();
    let end = position(bytes, start, &closing)?.checked_add(closing.len())?;
    Some(start..end)
}

fn position(bytes: &[u8], from: usize, wanted: &[u8]) -> Option<usize> {
    let mut windows = bytes.windows(wanted.len()).enumerate().skip(from);
    windows.find(|(_, window)| *window == wanted).map(|(at, _)| at)
}

fn last_position(bytes: &[u8], wanted: &[u8]) -> Option<usize> {
    bytes.windows(wanted.len()).rposition(|window| window == wanted)
}
