// SPDX-License-Identifier: LGPL-2.1-or-later
use crate::desk;
use crate::paper::Paper;
use office_core::drawing::{Stamp, TileStore};
use office_core::tiles::{Area, Gap, Scene, Tile, TILE};
use office_engine::Drawn;
use qmetaobject::prelude::*;
use qmetaobject::scenegraph::{ContainerNode, SGNode};
use qmetaobject::{QPointer, QQuickItem};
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
    viewX: qt_property!(f64; WRITE setViewX),
    viewY: qt_property!(f64; WRITE setViewY),
    gapAt: qt_property!(f64; WRITE setGapAt),
    gapHeight: qt_property!(f64; WRITE setGapHeight),
    viewer: u64,
    tiles: TileStore<Option<Picture>>,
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

    fn redraw(&self) {
        (self as &dyn QQuickItem).update();
    }

    fn put(&mut self, drawn: &Drawn, picture: Picture) {
        if self.tiles.put(drawn.tile, drawn.stamp, Some(picture)) {
            self.redraw();
        }
    }

    fn scene(&self, size: (f64, f64)) -> Scene {
        let bounds = (self as &dyn QQuickItem).bounding_rect();
        let window = Area::new(self.viewX, self.viewY, bounds.width, bounds.height);
        let gap = Gap {
            at: self.gapAt,
            height: self.gapHeight,
        };
        Scene::new(size.0 * self.zoom, size.1 * self.zoom, window, gap)
    }

    fn lay_tiles(&mut self, paper: &mut Paper) {
        let view = desk::view(self.document).filter(|_| self.zoom > 0.0);
        let (Some(view), Ok(page), Some(painter)) = (view, usize::try_from(self.page), desk::painter())
        else {
            paper.show(&[]);
            return;
        };
        let stamp = Stamp {
            revision: view.revision,
            page,
            zoom: self.zoom,
        };
        self.tiles.show(stamp);
        let scene = self.scene(view.page_size(page));
        let wanted = scene.wanted(f64::from(TILE));
        self.tiles.keep(&wanted);
        painter.wish(self.viewer, stamp, view, self.tiles.missing(&wanted));
        let held = |tile: &Tile| self.tiles.get_mut(*tile).is_some();
        paper.keep(&wanted.iter().copied().filter(held).collect::<Vec<Tile>>());
        self.load(paper, &wanted);
        let pieces: Vec<(Tile, Area, Area)> = scene
            .pieces()
            .iter()
            .map(|piece| (piece.tile, piece.source, piece.target))
            .collect();
        paper.show(&pieces);
    }

    fn load(&mut self, paper: &mut Paper, wanted: &[Tile]) {
        let item = self.get_cpp_object();
        let mut left = MOST_NEW_TILES;
        for tile in wanted {
            let Some(picture) = self.tiles.get_mut(*tile).filter(|picture| picture.is_some()) else {
                continue;
            };
            if left == 0 {
                self.redraw();
                return;
            }
            left -= 1;
            if let Some(Picture { size, pixels }) = picture.take() {
                paper.put(item, *tile, size, &pixels);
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
        SHOWN.with(|shown| shown.borrow_mut().insert(viewer, QPointer::from(&*self)));
        desk::painter();
        self.redraw();
    }

    fn geometry_changed(&mut self, _new: QRectF, _old: QRectF) {
        self.redraw();
    }

    fn update_paint_node(&mut self, node: SGNode<ContainerNode>) -> SGNode<ContainerNode> {
        let node = node.into_raw();
        if node.is_null() {
            self.tiles.clear();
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
