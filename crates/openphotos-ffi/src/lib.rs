use openphotos_core::{
    geometry::{Point, Rect, Size, View, pt, rect},
    layout::{Layout, LayoutInput},
};
use std::panic::{AssertUnwindSafe, catch_unwind};

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct OpRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl From<Rect> for OpRect {
    fn from(r: Rect) -> Self {
        Self {
            x: r.x,
            y: r.y,
            w: r.w,
            h: r.h,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OpLayoutInput {
    pub width: f32,
    pub height: f32,
    pub fullscreen: u8,
    pub view: u8,
    pub editing: u8,
    pub controls: u8,
    pub video: u8,
    pub error: u8,
    pub strip: u8,
    pub catalog_len: u32,
    pub trim: u8,
    pub photo_edit: u8,
    pub cropping: u8,
    pub info: u8,
    pub compare: u8,
    pub tile: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct OpLayout {
    pub screen: OpRect,
    pub top: OpRect,
    pub stage: OpRect,
    pub image: OpRect,
    pub pinned: OpRect,
    pub footer: OpRect,
    pub strip: OpRect,
    pub side: OpRect,
    pub grid_area: OpRect,
    pub cols: u32,
    pub row: f32,
    pub cell: f32,
    pub total: f32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct OpView {
    pub zoom: f32,
    pub has_zoom: u8,
    pub pan_x: f32,
    pub pan_y: f32,
    pub turns: u8,
}

fn rect_of(r: OpRect) -> Rect {
    rect(r.x, r.y, r.w, r.h)
}

fn view_of(v: OpView) -> View {
    View {
        zoom: (v.has_zoom != 0).then_some(v.zoom),
        pan: pt(v.pan_x, v.pan_y),
        turns: v.turns,
    }
}

fn guard<T>(fallback: T, f: impl FnOnce() -> T) -> T {
    catch_unwind(AssertUnwindSafe(f)).unwrap_or(fallback)
}

#[unsafe(no_mangle)]
pub extern "C" fn op_layout(input: OpLayoutInput) -> OpLayout {
    guard(OpLayout::default(), || {
        let layout = Layout::compute(LayoutInput {
            width: input.width,
            height: input.height,
            fullscreen: input.fullscreen != 0,
            view: input.view != 0,
            editing: input.editing != 0,
            controls: input.controls != 0,
            video: input.video != 0,
            error: input.error != 0,
            strip: input.strip != 0,
            catalog_len: input.catalog_len as usize,
            trim: input.trim != 0,
            photo_edit: input.photo_edit != 0,
            cropping: input.cropping != 0,
            info: input.info != 0,
            compare: input.compare != 0,
            tile: input.tile,
        });
        OpLayout {
            screen: layout.screen.into(),
            top: layout.top.into(),
            stage: layout.stage.into(),
            image: layout.image.into(),
            pinned: layout.pinned.into(),
            footer: layout.footer.into(),
            strip: layout.strip.into(),
            side: layout.side.into(),
            grid_area: layout.grid.area.into(),
            cols: layout.grid.cols as u32,
            row: layout.grid.row,
            cell: layout.grid.cell,
            total: layout.grid.total,
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn op_view_scale(
    view: OpView,
    area: OpRect,
    width: u32,
    height: u32,
    dpi: f32,
) -> f32 {
    guard(1., || {
        view_of(view).scale(rect_of(area), Size::new(width, height), dpi)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn op_view_bounds(
    view: OpView,
    area: OpRect,
    width: u32,
    height: u32,
    dpi: f32,
) -> OpRect {
    guard(OpRect::default(), || {
        view_of(view)
            .bounds(rect_of(area), Size::new(width, height), dpi)
            .into()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn op_view_zoom_at(
    view: OpView,
    area: OpRect,
    width: u32,
    height: u32,
    dpi: f32,
    x: f32,
    y: f32,
    scale: f32,
) -> OpView {
    guard(view, || {
        let mut next = view_of(view);
        next.zoom_at(
            rect_of(area),
            Size::new(width, height),
            dpi,
            Point { x, y },
            scale,
        );
        OpView {
            zoom: next.zoom.unwrap_or(0.),
            has_zoom: u8::from(next.zoom.is_some()),
            pan_x: next.pan.x,
            pan_y: next.pan.y,
            turns: next.turns,
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn op_view_drag(
    view: OpView,
    area: OpRect,
    image: OpRect,
    dx: f32,
    dy: f32,
) -> OpView {
    guard(view, || {
        let mut next = view_of(view);
        next.drag(rect_of(area), rect_of(image), pt(dx, dy));
        OpView {
            zoom: next.zoom.unwrap_or(0.),
            has_zoom: u8::from(next.zoom.is_some()),
            pan_x: next.pan.x,
            pan_y: next.pan.y,
            turns: next.turns,
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn op_view_rotate(view: OpView, clockwise: u8) -> OpView {
    guard(view, || {
        let mut next = view_of(view);
        next.rotate(clockwise != 0);
        OpView {
            zoom: 0.,
            has_zoom: 0,
            pan_x: 0.,
            pan_y: 0.,
            turns: next.turns,
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn op_view_fit(view: OpView) -> OpView {
    OpView {
        zoom: 0.,
        has_zoom: 0,
        pan_x: 0.,
        pan_y: 0.,
        turns: view.turns,
    }
}
