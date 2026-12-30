// SPDX-License-Identifier: LGPL-2.1-or-later
#![allow(clippy::useless_transmute)]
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
    whole: qt_signal!(revision: i32),
    told: u64,
    tell: Option<Box<dyn Fn(u64)>>,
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

    fn redraw(&self) {
        (self as &dyn QQuickItem).update();
    }

    fn put(&mut self, drawn: &Drawn, picture: Picture) {
        if self.layers.put(drawn.tile, drawn.stamp, Some(picture)) {
            self.redraw();
        }
    }

    fn sight(&self, page: (f64, f64)) -> Sight {
        let bounds = (self as &dyn QQuickItem).bounding_rect();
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
        self.layers.show(view.revision, page, sight, self.zooming);
        let ahead = |still: bool| if still { 0.0 } else { f64::from(TILE) };
        let wanted = self
            .layers
            .wanted_around(ahead(self.stillAcross), ahead(self.stillDown));
        self.layers.keep(&wanted);
        let stamp = self.layers.stamp();
        painter.wish(self.viewer, stamp, view, self.layers.missing(&wanted));
        paper.keep(&self.layers.held());
        self.load(paper, &wanted);
        self.layers.drop_covered(Option::is_none);
        paper.show(&self.layers.shown());
        self.tell_whole();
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
        let mut left = MOST_NEW_TILES;
        for tile in wanted {
            let Some(picture) = self.layers.get_mut(*tile).filter(|picture| picture.is_some()) else {
                continue;
            };
            if left == 0 {
                self.redraw();
                return;
            }
            left -= 1;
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
        unsafe {
            cpp::cpp!([item as "QQuickItem *"] { item->setFlag(QQuickItem::ItemHasContents); });
        }
        let viewer = self.viewer;
        let shown = QPointer::from(&*self);
        SHOWN.with(|all| all.borrow_mut().insert(viewer, shown.clone()));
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
        let mut paper = unsafe { Paper::on(node) };
        self.lay_tiles(&mut paper);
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
