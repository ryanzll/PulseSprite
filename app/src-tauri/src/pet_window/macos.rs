//! macOS floating sprite: a borderless, transparent, non-activating `NSPanel` that floats above
//! normal windows on every Space. Frames are premultiplied RGBA bitmaps drawn by a small `NSView`
//! subclass, so the shared `pulsesprite_core::pet_renderer` output is reused unchanged.
//!
//! All AppKit access happens on the main thread: `spawn` must be called there (Tauri's `setup`
//! closure is), and `send` hops onto the main queue.

use super::*;
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSBitmapImageRep, NSCompositingOperation, NSControlStateValueOn,
    NSDeviceRGBColorSpace, NSEvent, NSImage, NSMenu, NSMenuItem, NSPanel, NSScreen, NSView,
    NSWindow, NSWindowCollectionBehavior, NSWindowStyleMask, NSStatusWindowLevel, NSColor,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::cell::{Cell, RefCell};
use std::sync::mpsc::{self, Sender};

const TAG_SETTINGS: isize = 1;
const TAG_LOCK: isize = 2;
const TAG_METRICS: isize = 3;
const TAG_SIZE_48: isize = 48;
const TAG_SIZE_64: isize = 64;
const TAG_SIZE_96: isize = 96;
const TAG_HIDE: isize = 7;

/// Converts straight-alpha RGBA to premultiplied RGBA (the layout `NSBitmapImageRep` expects).
pub fn premultiply_rgba(src: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(src.len());
    for px in src.chunks_exact(4) {
        let a = px[3] as u32;
        if a == 255 {
            out.extend_from_slice(px);
        } else {
            let m = |c: u8| (((c as u32 * a) + 127) / 255) as u8;
            out.extend_from_slice(&[m(px[0]), m(px[1]), m(px[2]), px[3]]);
        }
    }
    out
}

/// Maps the shared 35-100 opacity setting to a 0-1 draw fraction (same clamp as Windows).
pub fn opacity_fraction(opacity: u8) -> f64 {
    opacity.clamp(35, 100) as f64 / 100.0
}

/// Converts a top-left-origin y (relative to the primary screen top) to an AppKit bottom-left y.
pub fn flip_y(primary_height: f64, top_y: f64, win_h: f64) -> f64 {
    primary_height - top_y - win_h
}

struct ViewIvars {
    image: RefCell<Option<Retained<NSImage>>>,
    fraction: Cell<f64>,
    event_tx: Sender<PetWindowEvent>,
    click_through: Cell<bool>,
    show_metrics: Cell<bool>,
    size_px: Cell<u32>,
    language: Cell<AppLanguage>,
}

define_class!(
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "PulseSpritePetView"]
    #[ivars = ViewIvars]
    struct PetView;

    impl PetView {
        #[unsafe(method(drawRect:))]
        fn draw_rect(&self, _dirty: NSRect) {
            if let Some(img) = self.ivars().image.borrow().as_ref() {
                img.drawInRect_fromRect_operation_fraction(
                    self.bounds(),
                    NSRect::ZERO,
                    NSCompositingOperation::SourceOver,
                    self.ivars().fraction.get(),
                );
            }
        }

        #[unsafe(method(isOpaque))]
        fn is_opaque(&self) -> bool {
            false
        }

        #[unsafe(method(acceptsFirstMouse:))]
        fn accepts_first_mouse(&self, _event: Option<&NSEvent>) -> bool {
            true
        }

        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            if event.clickCount() >= 2 {
                let _ = self.ivars().event_tx.send(PetWindowEvent::OpenSettings);
                return;
            }
            if let Some(win) = self.window() {
                // Runs the system drag loop and returns once the button is released.
                win.performWindowDragWithEvent(event);
                // The call may return before the drag finishes, so adopt whatever position the
                // window has now; `commit_frame` keeps adopting until the button is released.
                sync_position_from_window();
            }
        }

        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, event: &NSEvent) {
            let mtm = self.mtm();
            let iv = self.ivars();
            let s = i18n::strings(iv.language.get());
            let menu = NSMenu::new(mtm);
            let add = |title: &str, tag: isize, checked: bool| {
                let item = unsafe {
                    NSMenuItem::initWithTitle_action_keyEquivalent(
                        mtm.alloc(),
                        &NSString::from_str(title),
                        Some(sel!(menuAction:)),
                        &NSString::from_str(""),
                    )
                };
                unsafe { item.setTarget(Some(self)) };
                item.setTag(tag);
                if checked {
                    item.setState(NSControlStateValueOn);
                }
                menu.addItem(&item);
            };
            let sep = || menu.addItem(&NSMenuItem::separatorItem(mtm));
            add(s.pet_menu_settings, TAG_SETTINGS, false);
            sep();
            add(s.pet_menu_lock, TAG_LOCK, iv.click_through.get());
            add(s.pet_menu_metrics, TAG_METRICS, iv.show_metrics.get());
            sep();
            add(s.pet_menu_size_48, TAG_SIZE_48, iv.size_px.get() == 48);
            add(s.pet_menu_size_64, TAG_SIZE_64, iv.size_px.get() == 64);
            add(s.pet_menu_size_96, TAG_SIZE_96, iv.size_px.get() == 96);
            sep();
            add(s.pet_menu_hide, TAG_HIDE, false);
            NSMenu::popUpContextMenu_withEvent_forView(&menu, event, self);
        }

        #[unsafe(method(menuAction:))]
        fn menu_action(&self, sender: &NSMenuItem) {
            let tx = &self.ivars().event_tx;
            let ev = match sender.tag() {
                TAG_SETTINGS => PetWindowEvent::OpenSettings,
                TAG_LOCK => PetWindowEvent::ToggleClickThrough,
                TAG_METRICS => PetWindowEvent::ToggleShowMetrics,
                TAG_SIZE_48 => PetWindowEvent::SetSize(48),
                TAG_SIZE_64 => PetWindowEvent::SetSize(64),
                TAG_SIZE_96 => PetWindowEvent::SetSize(96),
                TAG_HIDE => PetWindowEvent::Hide,
                _ => return,
            };
            let _ = tx.send(ev);
        }
    }
);

impl PetView {
    fn new(mtm: MainThreadMarker, frame: NSRect, ivars: ViewIvars) -> Retained<Self> {
        let this = mtm.alloc::<Self>().set_ivars(ivars);
        unsafe { msg_send![super(this), initWithFrame: frame] }
    }
}

fn primary_height(mtm: MainThreadMarker) -> f64 {
    NSScreen::screens(mtm)
        .iter()
        .next()
        .map(|s| s.frame().size.height)
        .unwrap_or(900.0)
}

fn report_position(win: &NSWindow, tx: &Sender<PetWindowEvent>) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    let f = win.frame();
    let top_y = primary_height(mtm) - f.origin.y - f.size.height;
    let _ = tx.send(PetWindowEvent::PositionChanged(f.origin.x.round() as i32, top_y.round() as i32));
}

/// Pure decision: the window was moved by the user (drag) when its actual top-left differs from
/// the position we last applied. Returns the position to adopt.
pub fn moved_position(applied: Option<(i32, i32)>, actual: (i32, i32)) -> Option<(i32, i32)> {
    match applied {
        Some(a) if a != actual => Some(actual),
        _ => None,
    }
}

fn window_top_left(st: &MacPetState) -> (i32, i32) {
    let f = st.panel.frame();
    let top_y = primary_height(st.mtm) - f.origin.y - f.size.height;
    (f.origin.x.round() as i32, top_y.round() as i32)
}

/// Adopts a user drag into `st.pos` and reports it once the mouse button is released.
fn sync_position(st: &mut MacPetState) {
    if let Some(p) = moved_position(st.applied, window_top_left(st)) {
        st.pos = Some(p);
        st.applied = Some(p);
        st.report_pending = true;
    }
    if st.report_pending && NSEvent::pressedMouseButtons() == 0 {
        st.report_pending = false;
        if let Some((x, y)) = st.pos {
            let _ = st.event_tx.send(PetWindowEvent::PositionChanged(x, y));
        }
    }
}

fn sync_position_from_window() {
    STATE.with(|cell| {
        if let Ok(mut g) = cell.try_borrow_mut() {
            if let Some(st) = g.as_mut() {
                sync_position(st);
            }
        }
    });
}

/// Union of all screens in top-left-origin coordinates: `(x, y, w, h)`.
fn virtual_screen_bounds(mtm: MainThreadMarker) -> (i32, i32, i32, i32) {
    let ph = primary_height(mtm);
    let (mut minx, mut miny, mut maxx, mut maxy) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for s in NSScreen::screens(mtm).iter() {
        let f = s.frame();
        minx = minx.min(f.origin.x);
        maxx = maxx.max(f.origin.x + f.size.width);
        let top = ph - (f.origin.y + f.size.height);
        miny = miny.min(top);
        maxy = maxy.max(top + f.size.height);
    }
    if minx > maxx {
        return (0, 0, 1440, 900);
    }
    (minx as i32, miny as i32, (maxx - minx) as i32, (maxy - miny) as i32)
}

fn default_corner_position(mtm: MainThreadMarker, w: i32, h: i32) -> (i32, i32) {
    let ph = primary_height(mtm);
    match NSScreen::mainScreen(mtm) {
        Some(s) => {
            let v = s.visibleFrame();
            let right = v.origin.x + v.size.width;
            let bottom_top_y = ph - v.origin.y; // bottom edge in top-left coordinates
            (
                ((right as i32) - w - 16).max(v.origin.x as i32 + 8),
                ((bottom_top_y as i32) - h - 16).max((ph - v.origin.y - v.size.height) as i32 + 8),
            )
        }
        None => (1440 - w - 24, 900 - h - 56),
    }
}

struct MacPetState {
    mtm: MainThreadMarker,
    panel: Retained<NSPanel>,
    view: Retained<PetView>,
    event_tx: Sender<PetWindowEvent>,
    visible: bool,
    opacity: u8,
    pos: Option<(i32, i32)>,
    /// Top-left position last pushed to the panel (what a drag is detected against).
    applied: Option<(i32, i32)>,
    report_pending: bool,
    last_frame: Option<RgbaImage>,
}

thread_local! {
    static STATE: RefCell<Option<MacPetState>> = const { RefCell::new(None) };
}

fn build_image(frame: &RgbaImage) -> Option<Retained<NSImage>> {
    let (w, h) = (frame.width as isize, frame.height as isize);
    if w <= 0 || h <= 0 || frame.rgba.len() != (w * h * 4) as usize {
        return None;
    }
    let mtm = MainThreadMarker::new()?;
    let rep = unsafe {
        NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            mtm.alloc(),
            std::ptr::null_mut(),
            w,
            h,
            8,
            4,
            true,
            false,
            NSDeviceRGBColorSpace,
            w * 4,
            32,
        )?
    };
    let dst = rep.bitmapData();
    if dst.is_null() {
        return None;
    }
    let pm = premultiply_rgba(&frame.rgba);
    unsafe { std::ptr::copy_nonoverlapping(pm.as_ptr(), dst, pm.len()) };
    let img = NSImage::initWithSize(mtm.alloc(), NSSize::new(w as f64, h as f64));
    img.addRepresentation(&rep);
    Some(img)
}

fn commit_frame(st: &mut MacPetState) {
    let Some(frame) = st.last_frame.as_ref() else {
        return;
    };
    let (w, h) = (frame.width as i32, frame.height as i32);
    let Some(img) = build_image(frame) else {
        return;
    };
    sync_position(st);
    let bounds = virtual_screen_bounds(st.mtm);
    let (x, y) = match st.pos {
        Some((px, py)) => clamp_pet_position(px, py, w, h, bounds),
        None => default_corner_position(st.mtm, w, h),
    };
    st.pos = Some((x, y));
    st.applied = Some((x, y));
    let ph = primary_height(st.mtm);
    let rect = NSRect::new(
        NSPoint::new(x as f64, flip_y(ph, y as f64, h as f64)),
        NSSize::new(w as f64, h as f64),
    );
    let iv = st.view.ivars();
    *iv.image.borrow_mut() = Some(img);
    iv.fraction.set(opacity_fraction(st.opacity));
    st.panel.setFrame_display(rect, false);
    st.view.setNeedsDisplay(true);
    if st.visible {
        st.panel.orderFrontRegardless();
    }
}

fn apply(cmd: PetWindowCommand) {
    STATE.with(|cell| {
        let mut guard = cell.borrow_mut();
        let Some(st) = guard.as_mut() else {
            return;
        };
        match cmd {
            PetWindowCommand::SetVisible(v) => {
                st.visible = v;
                if v {
                    commit_frame(st);
                    if st.last_frame.is_some() {
                        st.panel.orderFrontRegardless();
                    }
                } else {
                    st.panel.orderOut(None);
                }
            }
            PetWindowCommand::UpdateFrame { rgba, opacity } => {
                st.last_frame = Some(rgba);
                st.opacity = opacity;
                if st.visible {
                    commit_frame(st);
                }
            }
            PetWindowCommand::SetClickThrough(ct) => {
                st.view.ivars().click_through.set(ct);
                st.panel.setIgnoresMouseEvents(ct);
            }
            PetWindowCommand::SetMenuState { click_through, show_metrics, size_px } => {
                let iv = st.view.ivars();
                iv.click_through.set(click_through);
                iv.show_metrics.set(show_metrics);
                iv.size_px.set(size_px);
                st.panel.setIgnoresMouseEvents(click_through);
            }
            PetWindowCommand::SetLanguage(l) => st.view.ivars().language.set(l),
            PetWindowCommand::ResetPosition => {
                st.pos = None;
                if st.visible {
                    commit_frame(st);
                    report_position(&st.panel, &st.event_tx);
                }
            }
            PetWindowCommand::Shutdown => {
                st.panel.orderOut(None);
                st.panel.close();
                *guard = None;
            }
        }
    });
}

pub struct PetWindowHandle;

impl PetWindowHandle {
    pub fn spawn(init: PetWindowInit) -> Result<(Self, Receiver<PetWindowEvent>), String> {
        let mtm = MainThreadMarker::new()
            .ok_or_else(|| "pet window must be created on the main thread".to_string())?;
        let (tx, rx) = mpsc::channel();

        let size = init.size_px.max(16) as f64;
        let rect = NSRect::new(NSPoint::new(0.0, 0.0), NSSize::new(size, size));
        let panel = NSPanel::initWithContentRect_styleMask_backing_defer(
            mtm.alloc(),
            rect,
            NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel,
            NSBackingStoreType::Buffered,
            false,
        );
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(false);
        panel.setHidesOnDeactivate(false);
        panel.setLevel(NSStatusWindowLevel);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::Stationary
                | NSWindowCollectionBehavior::FullScreenAuxiliary
                | NSWindowCollectionBehavior::IgnoresCycle,
        );
        panel.setIgnoresMouseEvents(init.click_through);

        let view = PetView::new(
            mtm,
            rect,
            ViewIvars {
                image: RefCell::new(None),
                fraction: Cell::new(opacity_fraction(init.opacity)),
                event_tx: tx.clone(),
                click_through: Cell::new(init.click_through),
                show_metrics: Cell::new(init.show_metrics),
                size_px: Cell::new(init.size_px),
                language: Cell::new(init.language),
            },
        );
        panel.setContentView(Some(&view));

        STATE.with(|cell| {
            *cell.borrow_mut() = Some(MacPetState {
                mtm,
                panel,
                view,
                event_tx: tx,
                visible: init.visible,
                opacity: init.opacity,
                pos: init.x.zip(init.y),
                applied: None,
                report_pending: false,
                last_frame: None,
            });
        });
        Ok((Self, rx))
    }

    pub fn send(&self, cmd: PetWindowCommand) {
        if MainThreadMarker::new().is_some() {
            apply(cmd);
        } else {
            DispatchQueue::main().exec_async(move || apply(cmd));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn premultiplies_alpha() {
        let out = premultiply_rgba(&[200, 100, 50, 128, 10, 20, 30, 255, 9, 9, 9, 0]);
        assert_eq!(&out[0..4], &[100, 50, 25, 128]);
        assert_eq!(&out[4..8], &[10, 20, 30, 255]);
        assert_eq!(&out[8..12], &[0, 0, 0, 0]);
    }

    #[test]
    fn opacity_is_clamped_like_windows() {
        assert_eq!(opacity_fraction(0), 0.35);
        assert_eq!(opacity_fraction(100), 1.0);
        assert_eq!(opacity_fraction(255), 1.0);
    }

    #[test]
    fn detects_user_drag() {
        assert_eq!(moved_position(Some((10, 20)), (10, 20)), None);
        assert_eq!(moved_position(Some((10, 20)), (50, 60)), Some((50, 60)));
        assert_eq!(moved_position(None, (50, 60)), None);
    }

    #[test]
    fn flips_y_between_coordinate_systems() {
        // 900pt tall screen, window 100 tall at top-left y=0 sits at AppKit y=800.
        assert_eq!(flip_y(900.0, 0.0, 100.0), 800.0);
        assert_eq!(flip_y(900.0, 800.0, 100.0), 0.0);
    }
}
