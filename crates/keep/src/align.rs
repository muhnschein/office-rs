// SPDX-License-Identifier: LGPL-2.1-or-later
use std::collections::HashMap;
use std::ops::Range;

const MAX_GRID: usize = 40_000;

struct Aligner<'a> {
    a: &'a [u64],
    b: &'a [u64],
    score: &'a dyn Fn(usize, usize) -> u32,
    out: Vec<(usize, usize)>,
}

pub fn align(a: &[u64], b: &[u64], score: &dyn Fn(usize, usize) -> u32) -> Vec<(usize, usize)> {
    let mut aligner = Aligner {
        a,
        b,
        score,
        out: Vec::new(),
    };
    let mut todo = vec![(0..a.len(), 0..b.len())];
    while let Some((ra, rb)) = todo.pop() {
        let (ra, rb) = aligner.trim(ra, rb);
        let anchors = aligner.anchors(&ra, &rb);
        if anchors.is_empty() {
            aligner.gap(ra, rb);
            continue;
        }
        let mut from = (ra.start, rb.start);
        for (i, j) in anchors {
            aligner.out.push((i, j));
            todo.push((from.0..i, from.1..j));
            from = (i + 1, j + 1);
        }
        todo.push((from.0..ra.end, from.1..rb.end));
    }
    aligner.out.sort_unstable();
    aligner.out
}

impl Aligner<'_> {
    fn trim(&mut self, mut ra: Range<usize>, mut rb: Range<usize>) -> (Range<usize>, Range<usize>) {
        while !ra.is_empty() && !rb.is_empty() && self.a[ra.start] == self.b[rb.start] {
            self.out.push((ra.start, rb.start));
            ra.start += 1;
            rb.start += 1;
        }
        while !ra.is_empty() && !rb.is_empty() && self.a[ra.end - 1] == self.b[rb.end - 1] {
            ra.end -= 1;
            rb.end -= 1;
            self.out.push((ra.end, rb.end));
        }
        (ra, rb)
    }

    fn anchors(&self, ra: &Range<usize>, rb: &Range<usize>) -> Vec<(usize, usize)> {
        let mut seen: HashMap<u64, (u32, u32, usize)> = HashMap::new();
        for j in rb.clone() {
            let e = seen.entry(self.b[j]).or_default();
            *e = (0, e.1 + 1, j);
        }
        for i in ra.clone() {
            seen.entry(self.a[i]).and_modify(|e| e.0 += 1);
        }
        let shared = ra.clone().filter_map(|i| match seen.get(&self.a[i]) {
            Some((1, 1, j)) => Some((i, *j)),
            _ => None,
        });
        longest_rising(shared.collect())
    }

    fn gap(&mut self, ra: Range<usize>, rb: Range<usize>) {
        if ra.len().saturating_mul(rb.len()) <= MAX_GRID {
            self.grid(ra, rb);
        } else {
            self.walk(ra, rb);
        }
    }

    fn walk(&mut self, ra: Range<usize>, rb: Range<usize>) {
        let mut j = rb.start;
        for i in ra {
            if let Some(hit) = (j..rb.end.min(j + 8)).find(|j| (self.score)(i, *j) > 0) {
                self.out.push((i, hit));
                j = hit + 1;
            }
        }
    }

    fn grid(&mut self, ra: Range<usize>, rb: Range<usize>) {
        let width = rb.len() + 1;
        let mut best = vec![0u32; (ra.len() + 1) * width];
        let mut score = vec![0u32; ra.len() * rb.len()];
        for x in (0..ra.len()).rev() {
            for y in (0..rb.len()).rev() {
                let s = (self.score)(ra.start + x, rb.start + y);
                score[x * rb.len() + y] = s;
                let skip = best[(x + 1) * width + y].max(best[x * width + y + 1]);
                best[x * width + y] = if s > 0 {
                    skip.max(s + best[(x + 1) * width + y + 1])
                } else {
                    skip
                };
            }
        }
        let (mut x, mut y) = (0, 0);
        while x < ra.len() && y < rb.len() {
            let here = best[x * width + y];
            let s = score[x * rb.len() + y];
            if s > 0 && here == s + best[(x + 1) * width + y + 1] {
                self.out.push((ra.start + x, rb.start + y));
                x += 1;
                y += 1;
            } else if here == best[(x + 1) * width + y] {
                x += 1;
            } else {
                y += 1;
            }
        }
    }
}

fn longest_rising(pairs: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    let mut tails: Vec<usize> = Vec::new();
    let mut before = vec![usize::MAX; pairs.len()];
    for (k, (_, j)) in pairs.iter().enumerate() {
        let at = tails.partition_point(|t| pairs[*t].1 < *j);
        if at > 0 {
            before[k] = tails[at - 1];
        }
        if at == tails.len() {
            tails.push(k);
        } else {
            tails[at] = k;
        }
    }
    let first = tails.last().copied();
    let mut out: Vec<_> = std::iter::successors(first, |k| Some(before[*k]).filter(|p| *p != usize::MAX))
        .map(|k| pairs[k])
        .collect();
    out.reverse();
    out
}

pub fn likeness(a: &str, b: &str) -> u32 {
    let longest = a.len().max(b.len());
    if longest == 0 {
        return 100;
    }
    let head = a.bytes().zip(b.bytes()).take_while(|(x, y)| x == y).count();
    let left = a.len().min(b.len()) - head;
    let tail = a
        .bytes()
        .rev()
        .zip(b.bytes().rev())
        .take(left)
        .take_while(|(x, y)| x == y)
        .count();
    ((head + tail) * 100 / longest) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn never(_: usize, _: usize) -> u32 {
        0
    }

    #[test]
    fn equal_ends_pair_from_both_sides() {
        assert_eq!(align(&[1, 2, 3, 9], &[1, 3, 9], &never), [(0, 0), (2, 1), (3, 2)]);
        assert_eq!(align(&[1, 1], &[1], &never), [(0, 0)]);
        assert_eq!(align(&[], &[1], &never), []);
        assert_eq!(align(&[1], &[], &never), []);
    }

    #[test]
    fn entries_met_once_on_both_sides_hold_the_rest_in_place() {
        let score = |i: usize, j: usize| [[0, 5], [5, 0]][i % 2][j % 2];
        let pairs = align(&[10, 11, 7, 12, 13, 8, 14], &[20, 7, 21, 22, 8, 23], &score);
        assert_eq!(pairs, [(1, 0), (2, 1), (3, 2), (4, 3), (5, 4), (6, 5)]);
    }

    #[test]
    fn crossing_entries_keep_the_longest_rising_run() {
        assert_eq!(
            align(&[0, 1, 2, 3, 4, 9], &[8, 4, 1, 2, 3, 0], &never),
            [(1, 2), (2, 3), (3, 4)]
        );
        assert_eq!(
            longest_rising(vec![(0, 3), (1, 1), (2, 4), (3, 2), (4, 5), (5, 3)]),
            [(1, 1), (3, 2), (5, 3)]
        );
        assert_eq!(longest_rising(Vec::new()), []);
    }

    #[test]
    fn the_best_total_wins_over_the_best_pair() {
        let table = [[40, 60, 0], [0, 45, 0], [0, 0, 1]];
        let score = |i: usize, j: usize| table[i][j];
        assert_eq!(align(&[1, 2, 3], &[4, 5, 6], &score), [(0, 0), (1, 1), (2, 2)]);
        let table = [[0, 9], [9, 0]];
        let score = |i: usize, j: usize| table[i][j];
        assert_eq!(align(&[1, 2], &[3, 4], &score).len(), 1);
    }

    struct Dice(u64);

    impl Dice {
        fn roll(&mut self, sides: u64) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) % sides
        }
    }

    fn best(table: &[Vec<u32>], i: usize, j: usize) -> u32 {
        if i == table.len() || j == table[0].len() {
            return 0;
        }
        let skip = best(table, i + 1, j).max(best(table, i, j + 1));
        skip.max(table[i][j] + best(table, i + 1, j + 1))
    }

    fn rising(pairs: &[(usize, usize)]) -> bool {
        pairs.windows(2).all(|p| p[0].0 < p[1].0 && p[0].1 < p[1].1)
    }

    #[test]
    fn a_grid_always_finds_the_best_total() {
        let mut dice = Dice(1);
        for _ in 0..400 {
            let (rows, columns) = (1 + dice.roll(5) as usize, 1 + dice.roll(5) as usize);
            let table: Vec<Vec<u32>> = (0..rows)
                .map(|_| {
                    (0..columns)
                        .map(|_| dice.roll(9).saturating_sub(3) as u32)
                        .collect()
                })
                .collect();
            let (a, b): (Vec<u64>, Vec<u64>) =
                ((0..rows as u64).collect(), (100..100 + columns as u64).collect());
            let pairs = align(&a, &b, &|i, j| table[i][j]);
            assert!(
                rising(&pairs) && pairs.iter().all(|(i, j)| table[*i][*j] > 0),
                "{table:?}"
            );
            let total: u32 = pairs.iter().map(|(i, j)| table[*i][*j]).sum();
            assert_eq!(total, best(&table, 0, 0), "{table:?}");
        }
    }

    #[test]
    fn no_entry_is_ever_paired_twice() {
        let mut dice = Dice(7);
        for _ in 0..400 {
            let mut list = |len: u64| -> Vec<u64> { (0..dice.roll(len)).map(|_| dice.roll(12)).collect() };
            let (a, b) = (list(12), list(12));
            let pairs = align(&a, &b, &|_, _| 1);
            assert!(rising(&pairs), "{a:?} {b:?} {pairs:?}");
            assert_eq!(pairs.is_empty(), a.is_empty() || b.is_empty());
        }
    }

    #[test]
    fn long_gaps_are_walked_with_a_short_look_ahead() {
        let (a, b): (Vec<u64>, Vec<u64>) = ((0..201).collect(), (1000..1201).collect());
        let near = |i: usize, j: usize| u32::from(j == i + 3);
        let pairs = align(&a, &b, &near);
        assert_eq!(pairs.len(), 198);
        assert!(pairs.iter().all(|(i, j)| *j == i + 3));
        let far = |i: usize, j: usize| u32::from(j == i + 8);
        assert_eq!(align(&a, &b, &far), []);
        let any: Vec<(usize, usize)> = (0..201).map(|i| (i, i)).collect();
        assert_eq!(align(&a, &b, &|_, _| 1), any);
    }

    #[test]
    fn likeness_is_the_shared_head_and_tail() {
        assert_eq!(likeness("", ""), 100);
        assert_eq!(likeness("abcd", ""), 0);
        assert_eq!(likeness("abcd", "abcd"), 100);
        assert_eq!(likeness("abcd", "abxd"), 75);
        assert_eq!(likeness("aaaa", "aa"), 50);
        assert_eq!(likeness("ab", "xy"), 0);
        assert_eq!(likeness("xbcd", "ybcd"), 75);
    }
}
