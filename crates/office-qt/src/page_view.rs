// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(unsafe_code)]
use crate::desk;
use crate::document::whole;
use crate::paper::Paper;
use office_core::layers::Layers;
use office_core::tiles::{Area, Gap, Sight, Tile, TILE};
use office_engine::Drawn;
use qmetaobject::prelude::*;
use qmetaobject::scenegraph::{ContainerNode, SGNode};
use qmetaobject::{queued_callback, QPointer, QQuickItem};
use std::cell::RefCell;
use std::collections::BTreeMap;

const MOST_NEW_TILES: usize = 3;

thread_local! {
    static SHOWN: RefCell<BTreeMap<u64, QPointer<PageView>>> = const { RefCell::new(BTreeMap::new()) };
}

struct Picture {
    size: (u32, u32),
    pixels: Vec<u32>,
}

#[derive(QObject, Default)]
#[allow(clippy::struct_excessive_bools)]
pub struct PageView {
    base: qt_base_class!(trait QQuickItem),
    document: qt_property!(i32; WRITE setDocument),
    revision: qt_property!(i32; WRITE setRevision),
    page: qt_property!(i32; WRITE setPage),
    zoom: qt_property!(f64; WRITE setZoom),
    zooming: qt_property!(bool; WRITE setZooming),
    viewX: qt_property!(f64; WRITE setViewX),
    viewY: qt_property!(f64; WRITE setViewY),
    gapAt: qt_property!(f64; WRITE setGapAt),
    gapHeight: qt_property!(f64; WRITE setGapHeight),
    stillAcross: qt_property!(bool; WRITE setStillAcross),
    stillDown: qt_property!(bool; WRITE setStillDown),
    resting: qt_property!(bool; WRITE setResting),
    filled: qt_property!(bool; NOTIFY filledChanged),
    filledChanged: qt_signal!(),
    whole: qt_signal!(revision: i32),
    told: u64,
    tell: Option<Box<dyn Fn(u64)>>,
    rests: u64,
    told_filled: bool,
    tell_filled: Option<Box<dyn Fn(u64)>>,
    viewer: u64,
    layers: Layers<Option<Picture>>,
}

impl PageView {
    fn setDocument(&mut self, document: i32) {
        self.document = document;
        self.redraw();
    }

    fn setRevision(&mut self, revision: i32) {
        self.revision = revision;
        self.redraw();
    }

    fn setPage(&mut self, page: i32) {
        self.page = page;
        self.redraw();
    }

    fn setZoom(&mut self, zoom: f64) {
        self.zoom = zoom;
        self.redraw();
    }

    fn setZooming(&mut self, zooming: bool) {
        self.zooming = zooming;
        self.redraw();
    }

    fn setViewX(&mut self, x: f64) {
        self.viewX = x;
        self.redraw();
    }

    fn setViewY(&mut self, y: f64) {
        self.viewY = y;
        self.redraw();
    }

    fn setGapAt(&mut self, at: f64) {
        self.gapAt = at;
        self.redraw();
    }

    fn setGapHeight(&mut self, height: f64) {
        self.gapHeight = height;
        self.redraw();
    }

    fn setStillAcross(&mut self, still: bool) {
        self.stillAcross = still;
        self.redraw();
    }

    fn setStillDown(&mut self, still: bool) {
        self.stillDown = still;
        self.redraw();
    }

    fn setResting(&mut self, resting: bool) {
        self.resting = resting;
        if resting {
            self.rest();
        } else {
            self.redraw();
        }
    }

    fn rest(&mut self) {
        self.rests = self.rests.wrapping_add(1);
        self.told_filled = false;
        if let Some(painter) = desk::painter() {
            painter.forget(self.viewer);
        }
        self.set_filled(false);
    }

    fn set_filled(&mut self, filled: bool) {
        if self.filled != filled {
            self.filled = filled;
            self.filledChanged();
        }
    }

    fn hear_filled(&mut self, rests: u64) {
        if self.rests == rests {
            self.set_filled(true);
        }
    }

    fn redraw(&self) {
        if !self.resting {
            <dyn QQuickItem>::update(self);
        }
    }

    fn put(&mut self, drawn: &Drawn, picture: Picture) {
        if self.layers.put(drawn.tile, drawn.stamp, Some(picture)) {
            self.redraw();
        }
    }

    fn sight(&self, page: (f64, f64)) -> Sight {
        let bounds = <dyn QQuickItem>::bounding_rect(self);
        Sight {
            page,
            zoom: self.zoom,
            window: Area::new(self.viewX, self.viewY, bounds.width, bounds.height),
            gap: Gap {
                at: self.gapAt,
                height: self.gapHeight,
            },
        }
    }

    fn lay_tiles(&mut self, paper: &mut Paper) {
        let view = desk::view(self.document).filter(|_| self.zoom > 0.0);
        let (Some(view), Ok(page), Some(painter)) = (view, usize::try_from(self.page), desk::painter())
        else {
            self.layers.clear();
            paper.keep(&[]);
            paper.show(&[]);
            return;
        };
        let sight = self.sight(view.page_size(page));
        self.layers
            .show(view.page_revision(page), page, sight, self.zooming);
        let wanted = self.wanted();
        self.layers.keep(&wanted);
        let stamp = self.layers.stamp();
        painter.wish(self.viewer, stamp, view, self.layers.missing(&wanted));
        paper.keep(&self.layers.held());
        self.load(paper, &wanted);
        self.layers.drop_covered(Option::is_none);
        paper.show(&self.layers.shown());
        self.tell_whole();
        self.tell_filled();
    }

    fn wanted(&self) -> Vec<Tile> {
        let ahead = |still: bool| if still { 0.0 } else { f64::from(TILE) };
        self.layers
            .wanted_around(ahead(self.stillAcross), ahead(self.stillDown))
    }

    fn tell_filled(&mut self) {
        if self.told_filled || !self.layers.is_filled(Option::is_none) {
            return;
        }
        if let Some(tell) = &self.tell_filled {
            tell(self.rests);
            self.told_filled = true;
        }
    }

    fn tell_whole(&mut self) {
        let news = self.layers.whole().filter(|revision| *revision != self.told);
        if let (Some(revision), Some(tell)) = (news, &self.tell) {
            tell(revision);
            self.told = revision;
        }
    }

    fn load(&mut self, paper: &mut Paper, wanted: &[Tile]) {
        let (item, layer) = (self.get_cpp_object(), self.layers.number());
        let mut free = 0..MOST_NEW_TILES;
        for tile in wanted {
            let Some(picture) = self.layers.get_mut(*tile).filter(|picture| picture.is_some()) else {
                continue;
            };
            if free.next().is_none() {
                self.redraw();
                return;
            }
            if let Some(Picture { size, pixels }) = picture.take() {
                paper.put(item, (layer, *tile), size, &pixels);
            }
        }
    }
}

impl QQuickItem for PageView {
    fn component_complete(&mut self) {
        self.viewer = desk::next_number().unsigned_abs().into();
        let item = self.get_cpp_object();
        // SAFETY: Qt completes a live item, and `item` is it.
        unsafe {
            cpp::cpp!([item as "QQuickItem *"] { item->setFlag(QQuickItem::ItemHasContents); });
        }
        let viewer = self.viewer;
        let shown = QPointer::from(&*self);
        SHOWN.with(|all| all.borrow_mut().insert(viewer, shown.clone()));
        let filling = shown.clone();
        self.tell_filled = Some(Box::new(queued_callback(move |rests| {
            if let Some(view) = filling.as_pinned() {
                view.borrow_mut().hear_filled(rests);
            }
        })));
        self.tell = Some(Box::new(queued_callback(move |revision| {
            if let Some(view) = shown.as_pinned() {
                view.borrow().whole(whole(revision));
            }
        })));
        desk::painter();
        self.redraw();
    }

    fn geometry_changed(&mut self, _new: QRectF, _old: QRectF) {
        self.redraw();
    }

    fn update_paint_node(&mut self, node: SGNode<ContainerNode>) -> SGNode<ContainerNode> {
        let node = node.into_raw();
        if node.is_null() {
            self.layers.clear();
        }
        // SAFETY: Qt hands back the node of the last call for this item, or null.
        let mut paper = unsafe { Paper::on(node) };
        if !self.resting {
            self.lay_tiles(&mut paper);
        }
        // SAFETY: `into_raw` gives a live node that nothing else owns.
        unsafe { SGNode::from_raw(paper.into_raw()) }
    }
}

impl Drop for PageView {
    fn drop(&mut self) {
        if let Some(painter) = desk::painter() {
            painter.forget(self.viewer);
        }
        let gone = SHOWN.try_with(|shown| shown.borrow_mut().remove(&self.viewer));
        drop(gone);
    }
}

pub fn deliver(drawn: Drawn, pixels: Vec<u32>) {
    if let Some(painter) = desk::painter() {
        painter.delivered(drawn.viewer, drawn.stamp, drawn.tile);
    }
    let item = SHOWN.with(|shown| shown.borrow().get(&drawn.viewer).cloned());
    if let Some(item) = item.as_ref().and_then(QPointer::as_pinned) {
        let picture = Picture {
            size: (drawn.raster.width, drawn.raster.height),
            pixels,
        };
        item.borrow_mut().put(&drawn, picture);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn span(view: &PageView) -> (usize, usize) {
        let wanted = view.wanted();
        let count = |of: fn(&Tile) -> u32| wanted.iter().map(of).collect::<std::collections::BTreeSet<_>>();
        (count(|tile| tile.column).len(), count(|tile| tile.row).len())
    }

    #[test]
    fn a_view_looks_ahead_only_where_it_scrolls() {
        let mut view = PageView::default();
        let window = Area::new(f64::from(TILE) * 2.0, f64::from(TILE) * 2.0, 100.0, 100.0);
        let sight = Sight {
            page: (9000.0, 9000.0),
            zoom: 1.0,
            window,
            gap: Gap::default(),
        };
        view.layers.show(1, 0, sight, false);
        assert_eq!(span(&view), (3, 3));
        view.setStillAcross(true);
        assert_eq!(span(&view), (1, 3));
        view.setStillDown(true);
        assert_eq!(span(&view), (1, 1));
        view.setStillAcross(false);
        assert_eq!(span(&view), (3, 1));
    }

    #[test]
    fn a_view_that_rested_since_is_not_filled_by_older_news() {
        let mut view = PageView::default();
        view.hear_filled(0);
        assert!(view.filled);
        view.setResting(true);
        assert!(!view.filled);
        view.setResting(false);
        view.hear_filled(0);
        assert!(!view.filled);
        view.hear_filled(1);
        assert!(view.filled);
    }
}
