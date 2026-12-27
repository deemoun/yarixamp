use super::*;
use std::ptr::null;
use windows_sys::{
    Win32::{
        Foundation::{HWND, LPARAM, LRESULT, WPARAM},
        UI::{Shell::*, WindowsAndMessaging::*},
    },
    core::w,
};
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

const CALLBACK: u32 = WM_APP + 114;
const KEY_SELECT: u32 = NIN_SELECT | 1;

pub(crate) fn owned_panel(window: &Window) {
    let Ok(handle) = window.window_handle() else {
        return;
    };
    let RawWindowHandle::Win32(handle) = handle.as_raw() else {
        return;
    };
    let hwnd = handle.hwnd.get() as HWND;
    // Apply before first show. Winit rewrites extended styles on level and visibility changes.
    unsafe {
        SetWindowSubclass(hwnd, Some(panel_style), 1, 0);
        let style = GetWindowLongW(hwnd, GWL_EXSTYLE) as u32;
        SetWindowLongW(
            hwnd,
            GWL_EXSTYLE,
            ((style | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW) as i32,
        );
    }
}

unsafe extern "system" fn panel_style(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    if msg == WM_STYLECHANGING && w as i32 == GWL_EXSTYLE && l != 0 {
        // Windows supplies a mutable STYLESTRUCT for the duration of this message.
        let style = unsafe { &mut *(l as *mut STYLESTRUCT) };
        style.styleNew = (style.styleNew | WS_EX_TOOLWINDOW) & !WS_EX_APPWINDOW;
    } else if msg == WM_NCDESTROY {
        unsafe { RemoveWindowSubclass(hwnd, Some(panel_style), id) };
    }
    unsafe { DefSubclassProc(hwnd, msg, w, l) }
}

pub(super) struct Icon {
    hwnd: HWND,
    restart: u32,
    proxy: EventLoopProxy<Message>,
}

impl Icon {
    pub(super) fn install(window: &Window, proxy: EventLoopProxy<Message>) -> Option<Rc<Self>> {
        let RawWindowHandle::Win32(handle) = window.window_handle().ok()?.as_raw() else {
            return None;
        };
        let hwnd = handle.hwnd.get() as HWND;
        let restart = unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) };
        let icon = Rc::new(Self {
            hwnd,
            restart,
            proxy,
        });
        // The icon stays at a stable address until Drop removes the subclass on this thread.
        if restart == 0
            || unsafe {
                SetWindowSubclass(
                    hwnd,
                    Some(callback),
                    CALLBACK as usize,
                    Rc::as_ptr(&icon) as usize,
                )
            } == 0
        {
            return None;
        }
        Some(icon)
    }
    fn data(&self) -> NOTIFYICONDATAW {
        NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as u32,
            hWnd: self.hwnd,
            uID: 1,
            ..Default::default()
        }
    }
    pub(super) fn add(&self) -> bool {
        let mut data = self.data();
        data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP;
        data.uCallbackMessage = CALLBACK;
        for (dst, src) in data.szTip.iter_mut().zip("YarixAmp".encode_utf16()) {
            *dst = src;
        }
        unsafe {
            // Borrow the icon owned by winit.
            data.hIcon = SendMessageW(self.hwnd, WM_GETICON, ICON_SMALL as usize, 0) as HICON;
            if data.hIcon.is_null() {
                data.hIcon = SendMessageW(self.hwnd, WM_GETICON, ICON_BIG as usize, 0) as HICON;
            }
            if data.hIcon.is_null() || Shell_NotifyIconW(NIM_ADD, &data) == 0 {
                return false;
            }
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            if Shell_NotifyIconW(NIM_SETVERSION, &data) == 0 {
                Shell_NotifyIconW(NIM_DELETE, &data);
                return false;
            }
        }
        true
    }
}
impl Drop for Icon {
    fn drop(&mut self) {
        unsafe {
            RemoveWindowSubclass(self.hwnd, Some(callback), CALLBACK as usize);
            Shell_NotifyIconW(NIM_DELETE, &self.data());
        }
    }
}

fn popup(hwnd: HWND, xy: WPARAM) -> Option<Action> {
    unsafe {
        let menu = CreatePopupMenu();
        if menu.is_null() {
            return None;
        }
        for (index, (_, label)) in MENU.iter().enumerate() {
            let wide: Vec<u16> = label.encode_utf16().chain([0]).collect();
            AppendMenuW(menu, MF_STRING, index + 1, wide.as_ptr());
        }
        SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(
            menu,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            xy as i16 as i32,
            (xy >> 16) as i16 as i32,
            0,
            hwnd,
            null(),
        );
        DestroyMenu(menu);
        PostMessageW(hwnd, WM_NULL, 0, 0);
        item(id)
    }
}

unsafe extern "system" fn callback(
    hwnd: HWND,
    msg: u32,
    w: WPARAM,
    l: LPARAM,
    _id: usize,
    data: usize,
) -> LRESULT {
    let icon = unsafe { &*(data as *const Icon) };
    if msg == icon.restart {
        let _ = icon.proxy.send_event(Message::Tray(Available(icon.add())));
    } else if msg == CALLBACK {
        let proxy = icon.proxy.clone();
        let action = match l as u32 & 0xffff {
            WM_CONTEXTMENU => popup(hwnd, w),
            NIN_SELECT | KEY_SELECT => Some(Activate),
            _ => None,
        };
        if let Some(action) = action {
            let _ = proxy.send_event(Message::Tray(action));
        }
        return 0;
    } else if msg == WM_SYSCOMMAND && w as u32 & 0xfff0 == SC_MINIMIZE {
        let _ = icon.proxy.send_event(Message::Tray(Hide));
        return 0;
    }
    unsafe { DefSubclassProc(hwnd, msg, w, l) }
}
