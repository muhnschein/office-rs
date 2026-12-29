// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::package::Package;
use crate::xml::{Edits, Id, Tree, ROOT};

#[derive(Default)]
struct Chart {
    plots: Vec<(String, usize)>,
    titles: Vec<String>,
    places: Vec<(usize, String)>,
    links: Vec<Id>,
}

fn read(tree: &Tree) -> Chart {
    let (mut out, mut series) = (Chart::default(), 0);
    for id in 0..tree.len() {
        let above = tree.parent(id);
        match tree.local(id) {
            "ser" => series += 1,
            "title" => out.titles.extend(words(tree, id)),
            "f" | "sqref" if tree.leaf_text(id).contains('!') => {
                let role = above.and_then(|up| tree.parent(up)).unwrap_or(ROOT);
                let inside = std::iter::successors(above, |up| tree.parent(*up));
                let own = inside.into_iter().any(|up| tree.local(up) == "ser");
                let at = if own { series } else { 0 };
                out.places.push((at, tree.local(role).to_string()));
                out.links.push(id);
            }
            name if name.ends_with("Chart") => {
                let all = tree.kids(id).filter(|k| tree.local(*k) == "ser").count();
                out.plots.push((name.replace("3D", ""), all));
            }
            _ => {}
        }
    }
    out
}

fn words(tree: &Tree, title: Id) -> Option<String> {
    let texts = tree.below(title).filter(|id| tree.local(*id) == "t");
    let all: String = texts.map(|id| tree.leaf_text(id)).collect();
    Some(all).filter(|all| !all.trim().is_empty())
}

pub fn followed(o: &Tree, n: &Tree) -> Option<Edits> {
    if [o, n].iter().any(|tree| tree.local(ROOT) != "chartSpace") {
        return None;
    }
    let (ours, theirs) = (read(o), read(n));
    let named = ours.titles.iter().all(|title| theirs.titles.contains(title));
    if !named || ours.plots != theirs.plots || ours.places != theirs.places {
        return None;
    }
    let both = ours.links.into_iter().zip(theirs.links);
    let moved = both.filter(|(i, j)| o.leaf_text(*i) != n.leaf_text(*j));
    Some(
        moved
            .map(|(i, j)| (o.inside(i), n.src()[n.inside(j)].to_string()))
            .collect(),
    )
}

pub fn is_chart(package: &Package, part: &str) -> bool {
    package
        .content_type(part)
        .is_some_and(|kind| kind.contains("chart"))
}

pub fn is_followed((a, x): (&Package, &str), (b, y): (&Package, &str)) -> bool {
    if !is_chart(b, y) {
        return false;
    }
    let trees = a.tree(x).ok().zip(b.tree(y).ok());
    let edits = trees.and_then(|(old, new)| followed(&old, &new));
    edits.is_some_and(|edits| edits.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(old: &str, new: &str) -> Option<String> {
        let tree = |inside: &str| {
            let source = format!("<chartSpace>{inside}</chartSpace>");
            Tree::parse(source.into_bytes()).unwrap_or_else(|_| unreachable!("{inside}"))
        };
        let (old, new) = (tree(old), tree(new));
        let edits = followed(&old, &new)?;
        crate::xml::splice(old.src(), edits)
            .ok()
            .map(|all| all.replace("<chartSpace>", "").replace("</chartSpace>", ""))
    }

    fn series(role: &str, place: &str) -> String {
        format!("<ser><{role}><ref><f>{place}</f></ref></{role}></ser>")
    }

    fn title(words: &str) -> String {
        format!("<title><t>{words}</t></title>")
    }

    #[test]
    fn a_chart_follows_only_what_plots_the_same_under_the_same_titles() {
        let plot = |kind: &str, inside: &str| format!("<{kind}>{inside}</{kind}>");
        let (old, new) = (series("val", "A!A1"), series("val", "B!A1"));
        let flat = plot("pieChart", &new);
        let round = plot("pie3DChart", &old);
        assert_eq!(moved(&round, &flat), Some(plot("pie3DChart", &new)));
        assert_eq!(moved(&round, &plot("barChart", &new)), None);
        let twice = plot("pieChart", &format!("{new}<ser/>"));
        assert_eq!(moved(&round, &twice), None);
        assert_eq!(moved(&round, &plot("pieChart", &series("cat", "B!A1"))), None);
        let titled = |words: &str, plot: &str| format!("{}{plot}", title(words));
        assert!(moved(&titled("a", &round), &titled("a", &flat)).is_some());
        assert!(moved(&titled(" ", &round), &titled("a", &flat)).is_some());
        assert_eq!(moved(&titled("b", &round), &titled("a", &flat)), None);
    }

    #[test]
    fn a_place_the_engine_does_not_write_back_stops_the_chart_from_following() {
        let outside = |place: &str| format!("<title><tx><ref><f>{place}</f></ref></tx></title>");
        let newer = "<ser><ext><full><sqref>A!B1</sqref></full></ext></ser>";
        assert_eq!(moved(&outside("A!A1"), ""), None);
        assert_eq!(moved(newer, "<ser/>"), None);
        assert_eq!(moved(&outside("word"), ""), Some(outside("word")));
        assert_eq!(moved(&outside("A!A1"), &outside("B!A1")), Some(outside("B!A1")));
        let first = format!("{}<ser/>", series("val", "A!A1"));
        assert_eq!(moved(&first, &format!("<ser/>{}", series("val", "B!A1"))), None);
    }

    #[test]
    fn only_charts_follow() {
        let tree = |source: &str| Tree::parse(source.into()).unwrap_or_else(|_| unreachable!());
        assert!(followed(&tree("<chartSpace/>"), &tree("<chartSpace/>")).is_some());
        assert!(followed(&tree("<chartSpace/>"), &tree("<other/>")).is_none());
        assert!(followed(&tree("<other/>"), &tree("<other/>")).is_none());
    }
}
