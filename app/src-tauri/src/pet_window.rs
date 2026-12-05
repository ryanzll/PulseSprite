use crate::i18n::{self, AppLanguage};
use pulsesprite_core::RgbaImage;
use std::sync::mpsc::Receiver;

#[derive(Debug, Clone)]
pub enum PetWindowCommand {
    SetVisible(bool),
    UpdateFrame { rgba: RgbaImage, opacity: u8 },
    SetClickThrough(bool),
    SetMenuState {
        click_through: bool,
        show_metrics: bool,
        size_px: u32,
    },
    SetLanguage(AppLanguage),
    ResetPosition,
    Shutdown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PetWindowEvent {
    PositionChanged(i32, i32),
    OpenSettings,
    ToggleClickThrough,
    ToggleShowMetrics,
    SetSize(u32),
    Hide,
}

#[derive(Debug, Clone)]
pub struct PetWindowInit {
    pub visible: bool,
    pub click_through: bool,
    pub show_metrics: bool,
    pub size_px: u32,
    pub opacity: u8,
    pub x: Option<i32>,
    pub y: Option<i32>,
    pub language: AppLanguage,
}

/// Clamps window top-left coordinate so at least the full widget remains visible inside virtual desktop bounds.
pub fn clamp_pet_position(
    x: i32,
    y: i32,
    win_w: i32,
    win_h: i32,
    bounds: (i32, i32, i32, i32),
) -> (i32, i32) {
    let (bx, by, bw, bh) = bounds;
    let max_x = (bx + bw - win_w.max(1)).max(bx);
    let max_y = (by + bh - win_h.max(1)).max(by);
    (x.clamp(bx, max_x), y.clamp(by, max_y))
}

#[cfg(windows)]
mod imp {
    use super::*;
    use pulsesprite_core::rgba_to_premultiplied_bgra;
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::ffi::c_void;
    use std::ptr::null_mut;
    use std::sync::mpsc::{self, Sender};
    use std::sync::{Arc, Mutex};
    use std::thread;
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, SelectObject, AC_SRC_ALPHA,
        AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, HBITMAP,
        HDC, HGDIOBJ,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
    use windows::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
        DispatchMessageW, GetCursorPos, GetMessageW, GetSystemMetrics, GetWindowLongW,
        GetWindowRect, IsWindowVisible, LoadCursorW, PostMessageW, PostQuitMessage,
        RegisterClassExW, SetForegroundWindow, SetWindowLongW, SetWindowPos, ShowWindow,
        SystemParametersInfoW, TrackPopupMenu, TranslateMessage, GWL_EXSTYLE, HMENU, HWND_TOPMOST,
        IDC_ARROW, MF_CHECKED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, SM_CXVIRTUALSCREEN,
        SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SPI_GETWORKAREA,
        SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_HIDE, SW_SHOWNOACTIVATE,
        SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_RETURNCMD,
        TPM_RIGHTBUTTON, ULW_ALPHA, WM_APP, WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONDOWN,
        WM_LBUTTONUP, WM_MOUSEMOVE, WM_NULL, WM_RBUTTONUP, WNDCLASSEXW, WS_EX_LAYERED,
        WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
    };
    use windows::Win32::UI::WindowsAndMessaging::UpdateLayeredWindow;

    const WM_PET_COMMAND: u32 = WM_APP + 1;
    const CMD_MENU_SETTINGS: usize = 1001;
    const CMD_MENU_LOCK: usize = 1002;
    const CMD_MENU_METRICS: usize = 1003;
    const CMD_MENU_SIZE_48: usize = 1004;
    const CMD_MENU_SIZE_64: usize = 1005;
    const CMD_MENU_SIZE_96: usize = 1006;
    const CMD_MENU_HIDE: usize = 1007;

    fn to_wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }

    struct DibBuffer {
        mem_dc: HDC,
        hbitmap: HBITMAP,
        old_obj: HGDIOBJ,
        bits_ptr: *mut u8,
        width: i32,
        height: i32,
    }

    impl DibBuffer {
        fn ensure(&mut self, w: i32, h: i32) -> bool {
            if w <= 0 || h <= 0 {
                return false;
            }
            if !self.hbitmap.0.is_null() && self.width == w && self.height == h {
                return true;
            }
            self.release_bitmap();
            if self.mem_dc.0.is_null() {
                self.mem_dc = unsafe { CreateCompatibleDC(None) };
                if self.mem_dc.0.is_null() {
                    return false;
                }
            }
            let mut bmi = BITMAPINFO::default();
            bmi.bmiHeader = BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w,
                biHeight: -h, // top-down DIB
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            };
            let mut bits: *mut c_void = null_mut();
            let bmp = unsafe {
                CreateDIBSection(self.mem_dc, &bmi, DIB_RGB_COLORS, &mut bits, None, 0)
            };
            match bmp {
                Ok(hbitmap) if !hbitmap.0.is_null() && !bits.is_null() => {
                    self.old_obj = unsafe { SelectObject(self.mem_dc, HGDIOBJ(hbitmap.0)) };
                    self.hbitmap = hbitmap;
                    self.bits_ptr = bits as *mut u8;
                    self.width = w;
                    self.height = h;
                    true
                }
                Ok(hbitmap) => {
                    if !hbitmap.0.is_null() {
                        unsafe {
                            let _ = DeleteObject(HGDIOBJ(hbitmap.0));
                        }
                    }
                    false
                }
                Err(_) => false,
            }
        }

        fn release_bitmap(&mut self) {
            if !self.hbitmap.0.is_null() {
                if !self.mem_dc.0.is_null() && !self.old_obj.0.is_null() {
                    unsafe {
                        SelectObject(self.mem_dc, self.old_obj);
                    }
                }
                unsafe {
                    let _ = DeleteObject(HGDIOBJ(self.hbitmap.0));
                }
                self.hbitmap = HBITMAP::default();
                self.old_obj = HGDIOBJ::default();
                self.bits_ptr = null_mut();
                self.width = 0;
                self.height = 0;
            }
        }
    }

    impl Drop for DibBuffer {
        fn drop(&mut self) {
            self.release_bitmap();
            if !self.mem_dc.0.is_null() {
                unsafe {
                    let _ = DeleteDC(self.mem_dc);
                }
                self.mem_dc = HDC::default();
            }
        }
    }

    struct WinPetState {
        hwnd: HWND,
        queue: Arc<Mutex<VecDeque<PetWindowCommand>>>,
        event_tx: Sender<PetWindowEvent>,
        visible: bool,
        click_through: bool,
        show_metrics: bool,
        size_px: u32,
        opacity: u8,
        language: AppLanguage,
        pos: Option<(i32, i32)>,
        last_frame: Option<RgbaImage>,
        dib: DibBuffer,
        dragging: bool,
        moved_during_drag: bool,
        drag_start_cursor: (i32, i32),
        drag_start_win: (i32, i32),
    }

    thread_local! {
        static WIN_STATE: RefCell<Option<WinPetState>> = const { RefCell::new(None) };
    }

    fn virtual_screen_bounds() -> (i32, i32, i32, i32) {
        unsafe {
            let x = GetSystemMetrics(SM_XVIRTUALSCREEN);
            let y = GetSystemMetrics(SM_YVIRTUALSCREEN);
            let w = GetSystemMetrics(SM_CXVIRTUALSCREEN).max(640);
            let h = GetSystemMetrics(SM_CYVIRTUALSCREEN).max(480);
            (x, y, w, h)
        }
    }

    fn default_corner_position(win_w: i32, win_h: i32) -> (i32, i32) {
        let mut rect = RECT::default();
        let ok = unsafe {
            SystemParametersInfoW(
                SPI_GETWORKAREA,
                0,
                Some((&mut rect as *mut RECT).cast::<c_void>()),
                SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
            )
        }
        .is_ok();
        if ok && rect.right > rect.left && rect.bottom > rect.top {
            let x = (rect.right - win_w - 16).max(rect.left + 8);
            let y = (rect.bottom - win_h - 16).max(rect.top + 8);
            (x, y)
        } else {
            let (vx, vy, vw, vh) = virtual_screen_bounds();
            (vx + vw - win_w - 24, vy + vh - win_h - 56)
        }
    }

    fn commit_frame(st: &mut WinPetState) {
        let Some(ref frame) = st.last_frame else {
            return;
        };
        let w = frame.width as i32;
        let h = frame.height as i32;
        if w <= 0 || h <= 0 || !st.dib.ensure(w, h) {
            return;
        }

        let bgra = rgba_to_premultiplied_bgra(frame);
        let expected_bytes = (w as usize) * (h as usize) * 4;
        if bgra.len() == expected_bytes && !st.dib.bits_ptr.is_null() {
            unsafe {
                std::ptr::copy_nonoverlapping(bgra.as_ptr(), st.dib.bits_ptr, expected_bytes);
            }
        }

        let bounds = virtual_screen_bounds();
        let (x, y) = match st.pos {
            Some((px, py)) => clamp_pet_position(px, py, w, h, bounds),
            None => {
                let d = default_corner_position(w, h);
                st.pos = Some(d);
                d
            }
        };
        st.pos = Some((x, y));

        let pt_dst = POINT { x, y };
        let size = SIZE { cx: w, cy: h };
        let pt_src = POINT { x: 0, y: 0 };
        let alpha = ((st.opacity.clamp(35, 100) as u16 * 255) / 100).clamp(1, 255) as u8;
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: alpha,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };

        unsafe {
            let _ = UpdateLayeredWindow(
                st.hwnd,
                None,
                Some(&pt_dst),
                Some(&size),
                st.dib.mem_dc,
                Some(&pt_src),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            );
        }
    }

    fn apply_click_through_style(hwnd: HWND, click_through: bool) {
        unsafe {
            let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
            let next = if click_through {
                ex | (WS_EX_TRANSPARENT.0 as i32)
            } else {
                ex & !(WS_EX_TRANSPARENT.0 as i32)
            };
            if next != ex {
                SetWindowLongW(hwnd, GWL_EXSTYLE, next);
                let _ = SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                );
            }
        }
    }

    fn process_queued_commands(hwnd: HWND) {
        let mut drained = Vec::new();
        WIN_STATE.with(|cell| {
            if let Some(st) = cell.borrow().as_ref() {
                let mut q = st.queue.lock().unwrap();
                while let Some(cmd) = q.pop_front() {
                    drained.push(cmd);
                }
            }
        });

        for cmd in drained {
            match cmd {
                PetWindowCommand::SetVisible(vis) => {
                    let has_frame = WIN_STATE.with(|cell| {
                        if let Some(st) = cell.borrow_mut().as_mut() {
                            st.visible = vis;
                            if vis && st.last_frame.is_some() {
                                commit_frame(st);
                                return true;
                            }
                        }
                        false
                    });
                    unsafe {
                        if vis && has_frame {
                            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                            let _ = SetWindowPos(
                                hwnd,
                                HWND_TOPMOST,
                                0,
                                0,
                                0,
                                0,
                                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                            );
                        } else if !vis {
                            let _ = ShowWindow(hwnd, SW_HIDE);
                        }
                    }
                }
                PetWindowCommand::UpdateFrame { rgba, opacity } => {
                    let should_show = WIN_STATE.with(|cell| {
                        if let Some(st) = cell.borrow_mut().as_mut() {
                            st.last_frame = Some(rgba);
                            st.opacity = opacity;
                            if st.visible {
                                commit_frame(st);
                                return true;
                            }
                        }
                        false
                    });
                    if should_show && unsafe { !IsWindowVisible(hwnd).as_bool() } {
                        unsafe {
                            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                            let _ = SetWindowPos(
                                hwnd,
                                HWND_TOPMOST,
                                0,
                                0,
                                0,
                                0,
                                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                            );
                        }
                    }
                }
                PetWindowCommand::SetClickThrough(ct) => {
                    WIN_STATE.with(|cell| {
                        if let Some(st) = cell.borrow_mut().as_mut() {
                            st.click_through = ct;
                        }
                    });
                    apply_click_through_style(hwnd, ct);
                }
                PetWindowCommand::SetMenuState {
                    click_through,
                    show_metrics,
                    size_px,
                } => {
                    let mut changed_ct = false;
                    WIN_STATE.with(|cell| {
                        if let Some(st) = cell.borrow_mut().as_mut() {
                            if st.click_through != click_through {
                                st.click_through = click_through;
                                changed_ct = true;
                            }
                            st.show_metrics = show_metrics;
                            st.size_px = size_px;
                        }
                    });
                    if changed_ct {
                        apply_click_through_style(hwnd, click_through);
                    }
                }
                PetWindowCommand::SetLanguage(lang) => {
                    WIN_STATE.with(|cell| {
                        if let Some(st) = cell.borrow_mut().as_mut() {
                            st.language = lang;
                        }
                    });
                }
                PetWindowCommand::ResetPosition => {
                    WIN_STATE.with(|cell| {
                        if let Some(st) = cell.borrow_mut().as_mut() {
                            st.pos = None;
                            if st.visible {
                                commit_frame(st);
                            }
                        }
                    });
                }
                PetWindowCommand::Shutdown => {
                    unsafe {
                        let _ = DestroyWindow(hwnd);
                    }
                    return;
                }
            }
        }
    }

    fn show_context_menu(hwnd: HWND) {
        let snapshot = WIN_STATE.with(|cell| {
            cell.borrow().as_ref().map(|st| {
                (
                    st.click_through,
                    st.show_metrics,
                    st.size_px,
                    st.language,
                    st.event_tx.clone(),
                )
            })
        });
        let Some((click_through, show_metrics, size_px, language, event_tx)) = snapshot else {
            return;
        };
        let s = i18n::strings(language);

        unsafe {
            let Ok(hmenu) = CreatePopupMenu() else {
                return;
            };
            let append_item = |menu: HMENU, flags, id: usize, text: &str| {
                let wide = to_wide(text);
                let _ = AppendMenuW(menu, flags, id, PCWSTR::from_raw(wide.as_ptr()));
            };

            append_item(hmenu, MF_STRING, CMD_MENU_SETTINGS, s.pet_menu_settings);
            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
            append_item(
                hmenu,
                MF_STRING | if click_through { MF_CHECKED } else { MF_UNCHECKED },
                CMD_MENU_LOCK,
                s.pet_menu_lock,
            );
            append_item(
                hmenu,
                MF_STRING | if show_metrics { MF_CHECKED } else { MF_UNCHECKED },
                CMD_MENU_METRICS,
                s.pet_menu_metrics,
            );
            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
            append_item(
                hmenu,
                MF_STRING | if size_px == 48 { MF_CHECKED } else { MF_UNCHECKED },
                CMD_MENU_SIZE_48,
                s.pet_menu_size_48,
            );
            append_item(
                hmenu,
                MF_STRING | if size_px == 64 { MF_CHECKED } else { MF_UNCHECKED },
                CMD_MENU_SIZE_64,
                s.pet_menu_size_64,
            );
            append_item(
                hmenu,
                MF_STRING | if size_px == 96 { MF_CHECKED } else { MF_UNCHECKED },
                CMD_MENU_SIZE_96,
                s.pet_menu_size_96,
            );
            let _ = AppendMenuW(hmenu, MF_SEPARATOR, 0, PCWSTR::null());
            append_item(hmenu, MF_STRING, CMD_MENU_HIDE, s.pet_menu_hide);

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(hwnd);
            let selected = TrackPopupMenu(
                hmenu,
                TPM_RETURNCMD | TPM_RIGHTBUTTON | TPM_LEFTALIGN | TPM_BOTTOMALIGN,
                pt.x,
                pt.y,
                0,
                hwnd,
                None,
            );
            let _ = PostMessageW(hwnd, WM_NULL, WPARAM(0), LPARAM(0));
            let _ = DestroyMenu(hmenu);

            let cmd_id = selected.0 as usize;
            match cmd_id {
                CMD_MENU_SETTINGS => {
                    let _ = event_tx.send(PetWindowEvent::OpenSettings);
                }
                CMD_MENU_LOCK => {
                    let _ = event_tx.send(PetWindowEvent::ToggleClickThrough);
                }
                CMD_MENU_METRICS => {
                    let _ = event_tx.send(PetWindowEvent::ToggleShowMetrics);
                }
                CMD_MENU_SIZE_48 => {
                    let _ = event_tx.send(PetWindowEvent::SetSize(48));
                }
                CMD_MENU_SIZE_64 => {
                    let _ = event_tx.send(PetWindowEvent::SetSize(64));
                }
                CMD_MENU_SIZE_96 => {
                    let _ = event_tx.send(PetWindowEvent::SetSize(96));
                }
                CMD_MENU_HIDE => {
                    let _ = event_tx.send(PetWindowEvent::Hide);
                }
                _ => {}
            }
        }
    }

    unsafe extern "system" fn pet_wnd_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        match msg {
            WM_PET_COMMAND => {
                process_queued_commands(hwnd);
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let mut pt = POINT::default();
                let mut rect = RECT::default();
                let _ = GetCursorPos(&mut pt);
                let _ = GetWindowRect(hwnd, &mut rect);
                let started = WIN_STATE.with(|cell| {
                    if let Some(st) = cell.borrow_mut().as_mut() {
                        if !st.click_through {
                            st.dragging = true;
                            st.moved_during_drag = false;
                            st.drag_start_cursor = (pt.x, pt.y);
                            st.drag_start_win = (rect.left, rect.top);
                            return true;
                        }
                    }
                    false
                });
                if started {
                    let _ = SetCapture(hwnd);
                }
                LRESULT(0)
            }
            WM_MOUSEMOVE => {
                let move_target = WIN_STATE.with(|cell| {
                    let mut borrowed = cell.borrow_mut();
                    let st = borrowed.as_mut()?;
                    if !st.dragging {
                        return None;
                    }
                    let mut pt = POINT::default();
                    let _ = GetCursorPos(&mut pt);
                    let dx = pt.x - st.drag_start_cursor.0;
                    let dy = pt.y - st.drag_start_cursor.1;
                    if dx.abs() >= 3 || dy.abs() >= 3 {
                        st.moved_during_drag = true;
                    }
                    let w = st.dib.width.max(48);
                    let h = st.dib.height.max(48);
                    let clamped = clamp_pet_position(
                        st.drag_start_win.0 + dx,
                        st.drag_start_win.1 + dy,
                        w,
                        h,
                        virtual_screen_bounds(),
                    );
                    st.pos = Some(clamped);
                    Some(clamped)
                });
                if let Some((nx, ny)) = move_target {
                    let _ = SetWindowPos(
                        hwnd,
                        HWND_TOPMOST,
                        nx,
                        ny,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOACTIVATE,
                    );
                }
                LRESULT(0)
            }
            WM_LBUTTONUP => {
                let _ = ReleaseCapture();
                let finished_pos = WIN_STATE.with(|cell| {
                    let mut borrowed = cell.borrow_mut();
                    let st = borrowed.as_mut()?;
                    if st.dragging {
                        st.dragging = false;
                        if st.moved_during_drag {
                            return st.pos.map(|(x, y)| (x, y, st.event_tx.clone()));
                        }
                    }
                    None
                });
                if let Some((x, y, tx)) = finished_pos {
                    let _ = tx.send(PetWindowEvent::PositionChanged(x, y));
                }
                LRESULT(0)
            }
            WM_LBUTTONDBLCLK => {
                let tx = WIN_STATE.with(|cell| cell.borrow().as_ref().map(|st| st.event_tx.clone()));
                if let Some(tx) = tx {
                    let _ = tx.send(PetWindowEvent::OpenSettings);
                }
                LRESULT(0)
            }
            WM_RBUTTONUP => {
                show_context_menu(hwnd);
                LRESULT(0)
            }
            WM_DESTROY => {
                WIN_STATE.with(|cell| {
                    *cell.borrow_mut() = None;
                });
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    pub struct PetWindowHandle {
        hwnd_raw: Mutex<isize>,
        queue: Arc<Mutex<VecDeque<PetWindowCommand>>>,
    }

    impl PetWindowHandle {
        pub fn spawn(init: PetWindowInit) -> Result<(Self, Receiver<PetWindowEvent>), String> {
            let (ev_tx, ev_rx) = mpsc::channel::<PetWindowEvent>();
            let (ready_tx, ready_rx) = mpsc::channel::<Result<isize, String>>();
            let queue = Arc::new(Mutex::new(VecDeque::new()));
            let queue_thread = Arc::clone(&queue);

            thread::Builder::new()
                .name("pet-window-thread".to_string())
                .spawn(move || unsafe {
                    let hinstance: HINSTANCE = match GetModuleHandleW(None) {
                        Ok(h) => HINSTANCE(h.0),
                        Err(e) => {
                            let _ = ready_tx.send(Err(format!("GetModuleHandleW failed: {e}")));
                            return;
                        }
                    };
                    let class_name = w!("PulseSprite_FloatingPetWindow");
                    let cursor = LoadCursorW(None, IDC_ARROW).unwrap_or_default();
                    let wc = WNDCLASSEXW {
                        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
                        style: windows::Win32::UI::WindowsAndMessaging::CS_DBLCLKS,
                        lpfnWndProc: Some(pet_wnd_proc),
                        hInstance: hinstance,
                        hCursor: cursor,
                        lpszClassName: class_name,
                        ..Default::default()
                    };
                    RegisterClassExW(&wc);

                    let mut ex_style =
                        WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
                    if init.click_through {
                        ex_style |= WS_EX_TRANSPARENT;
                    }

                    let hwnd_res = CreateWindowExW(
                        ex_style,
                        class_name,
                        w!("PulseSprite Floating Pet"),
                        WS_POPUP,
                        init.x.unwrap_or(100),
                        init.y.unwrap_or(100),
                        64,
                        64,
                        None,
                        None,
                        hinstance,
                        None,
                    );
                    let hwnd = match hwnd_res {
                        Ok(h) if !h.0.is_null() => h,
                        Ok(_) => {
                            let _ = ready_tx.send(Err("CreateWindowExW returned null HWND".into()));
                            return;
                        }
                        Err(e) => {
                            let _ = ready_tx.send(Err(format!("CreateWindowExW failed: {e}")));
                            return;
                        }
                    };

                    let pos = match (init.x, init.y) {
                        (Some(x), Some(y)) => Some((x, y)),
                        _ => None,
                    };

                    WIN_STATE.with(|cell| {
                        *cell.borrow_mut() = Some(WinPetState {
                            hwnd,
                            queue: Arc::clone(&queue_thread),
                            event_tx: ev_tx,
                            visible: init.visible,
                            click_through: init.click_through,
                            show_metrics: init.show_metrics,
                            size_px: init.size_px,
                            opacity: init.opacity,
                            language: init.language,
                            pos,
                            last_frame: None,
                            dib: DibBuffer {
                                mem_dc: HDC::default(),
                                hbitmap: HBITMAP::default(),
                                old_obj: HGDIOBJ::default(),
                                bits_ptr: null_mut(),
                                width: 0,
                                height: 0,
                            },
                            dragging: false,
                            moved_during_drag: false,
                            drag_start_cursor: (0, 0),
                            drag_start_win: (0, 0),
                        });
                    });

                    let _ = ready_tx.send(Ok(hwnd.0 as isize));

                    let mut msg = MSG::default();
                    while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                        let _ = TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                })
                .map_err(|e| format!("spawn pet-window-thread failed: {e}"))?;

            let hwnd_raw = ready_rx
                .recv()
                .map_err(|e| format!("pet window init channel closed: {e}"))??;

            Ok((
                Self {
                    hwnd_raw: Mutex::new(hwnd_raw),
                    queue,
                },
                ev_rx,
            ))
        }

        pub fn send(&self, cmd: PetWindowCommand) {
            let raw = *self.hwnd_raw.lock().unwrap();
            if raw == 0 {
                return;
            }
            {
                let mut q = self.queue.lock().unwrap();
                if matches!(cmd, PetWindowCommand::UpdateFrame { .. }) {
                    // Drop superseded unrendered frames to keep latency tight without queue buildup.
                    q.retain(|c| !matches!(c, PetWindowCommand::UpdateFrame { .. }));
                }
                q.push_back(cmd);
            }
            let hwnd = HWND(raw as *mut c_void);
            unsafe {
                let _ = PostMessageW(hwnd, WM_PET_COMMAND, WPARAM(0), LPARAM(0));
            }
        }
    }
}

#[cfg(target_os = "macos")]
#[path = "pet_window_macos.rs"]
mod imp;

#[cfg(not(any(windows, target_os = "macos")))]
mod imp {
    use super::*;
    use std::sync::mpsc;

    // Platform adapter stub for platforms without a native floating-sprite window yet.
    pub struct PetWindowHandle;

    impl PetWindowHandle {
        pub fn spawn(_init: PetWindowInit) -> Result<(Self, Receiver<PetWindowEvent>), String> {
            let (_tx, rx) = mpsc::channel();
            Ok((Self, rx))
        }

        pub fn send(&self, _cmd: PetWindowCommand) {}
    }
}

pub use imp::PetWindowHandle;

#[cfg(test)]
mod tests {
    use super::clamp_pet_position;

    #[test]
    fn clamps_offscreen_coordinates_back_into_bounds() {
        let bounds = (0, 0, 1920, 1080);
        assert_eq!(clamp_pet_position(-100, -50, 128, 110, bounds), (0, 0));
        assert_eq!(
            clamp_pet_position(2500, 1800, 128, 110, bounds),
            (1920 - 128, 1080 - 110)
        );
        assert_eq!(clamp_pet_position(800, 400, 128, 110, bounds), (800, 400));
    }
}
