use super::language::tr;
// Local-only system integration; no browser or network file providers.
use std::{
    mem::{size_of, zeroed},
    path::PathBuf,
    ptr::{null, null_mut},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, OnceLock, Weak,
    },
};
use vault_core::Vault;
use windows_sys::Win32::{
    Foundation::*,
    System::{DataExchange::*, LibraryLoader::*, Memory::*, RemoteDesktop::*},
    UI::{Controls::Dialogs::*, Input::KeyboardAndMouse::GetActiveWindow, WindowsAndMessaging::*},
};
use zeroize::Zeroizing;
static LOCKED: AtomicBool = AtomicBool::new(false);
static ENGINE: OnceLock<Weak<Mutex<Vault>>> = OnceLock::new();
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
pub fn take_system_lock() -> bool {
    LOCKED.swap(false, Ordering::SeqCst)
}
unsafe extern "system" fn events(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if (msg == WM_WTSSESSION_CHANGE && [2, 4, 7].contains(&(wp as u32)))
        || (msg == WM_POWERBROADCAST && wp == 4)
    {
        LOCKED.store(true, Ordering::SeqCst);
        if let Some(v) = ENGINE.get().and_then(Weak::upgrade) {
            if let Ok(mut v) = v.try_lock() {
                v.lock();
            }
        }
    }
    match msg {
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            WTSUnRegisterSessionNotification(hwnd);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
pub fn watch(engine: &Arc<Mutex<Vault>>) {
    let _ = ENGINE.set(Arc::downgrade(engine));
    std::thread::spawn(|| unsafe {
        let name = wide("QimiSessionEvents");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(events),
            hInstance: instance,
            lpszClassName: name.as_ptr(),
            ..zeroed()
        };
        RegisterClassW(&wc);
        let hwnd = CreateWindowExW(
            0,
            name.as_ptr(),
            name.as_ptr(),
            0,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION);
        let mut m: MSG = zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
    });
}
pub fn file_dialog(save: bool) -> Option<PathBuf> {
    unsafe {
        let mut path = vec![0u16; 32768];
        if save {
            let n = wide("hexa-backup.pvault");
            path[..n.len()].copy_from_slice(&n);
        }
        let filter = wide(&format!("{}\0*.pvault\0\0", tr("ui_file_filter")));
        let ext = wide("pvault");
        let mut f: OPENFILENAMEW = zeroed();
        f.lStructSize = size_of::<OPENFILENAMEW>() as u32;
        f.hwndOwner = GetActiveWindow();
        f.lpstrFile = path.as_mut_ptr();
        f.nMaxFile = path.len() as u32;
        f.lpstrFilter = filter.as_ptr();
        f.lpstrDefExt = ext.as_ptr();
        f.Flags = OFN_NOCHANGEDIR
            | OFN_PATHMUSTEXIST
            | OFN_NODEREFERENCELINKS
            | if save { 0 } else { OFN_FILEMUSTEXIST };
        if (if save {
            GetSaveFileNameW(&mut f)
        } else {
            GetOpenFileNameW(&mut f)
        }) == 0
        {
            return None;
        }
        let len = path.iter().position(|&c| c == 0)?;
        Some(PathBuf::from(String::from_utf16_lossy(&path[..len])))
    }
}
pub fn copy(text: &str) -> Result<u32, &'static str> {
    unsafe {
        if text.is_empty() {
            return Err(tr("ui_112_this_field_is_empty"));
        }
        if OpenClipboard(GetActiveWindow()) == 0 {
            return Err(tr("ui_113_clipboard_is_busy_try_again_shortly"));
        }
        let data = Zeroizing::new(wide(text));
        let mem = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
        if mem.is_null() {
            CloseClipboard();
            return Err(tr("ui_114_cannot_allocate_clipboard_memory"));
        }
        let ptr = GlobalLock(mem) as *mut u16;
        if ptr.is_null() {
            GlobalFree(mem);
            CloseClipboard();
            return Err(tr("ui_115_cannot_write_to_the_clipboard"));
        }
        std::ptr::copy_nonoverlapping(data.as_ptr(), ptr, data.len());
        GlobalUnlock(mem);
        EmptyClipboard();
        if SetClipboardData(13, mem).is_null() {
            GlobalFree(mem);
            CloseClipboard();
            return Err(tr("ui_115_cannot_write_to_the_clipboard"));
        }
        for label in ["CanIncludeInClipboardHistory", "CanUploadToCloudClipboard"] {
            let format = RegisterClipboardFormatW(wide(label).as_ptr());
            let data = GlobalAlloc(GMEM_MOVEABLE | GMEM_ZEROINIT, 4);
            if !data.is_null() && SetClipboardData(format, data).is_null() {
                GlobalFree(data);
            }
        }
        let sequence = GetClipboardSequenceNumber();
        CloseClipboard();
        Ok(sequence)
    }
}
pub fn clear_clipboard(sequence: u32) {
    unsafe {
        if OpenClipboard(null_mut()) != 0 {
            if GetClipboardSequenceNumber() == sequence {
                EmptyClipboard();
            }
            CloseClipboard();
        }
    }
}
