use std::{mem::zeroed, ptr::null, sync::OnceLock};
use tokio::sync::mpsc::UnboundedSender;
use windows_sys::Win32::{
    Foundation::{GetLastError, HWND, LPARAM, LRESULT, WPARAM},
    System::LibraryLoader::GetModuleHandleW,
    System::RemoteDesktop::{
        NOTIFY_FOR_THIS_SESSION, WTS_SESSION_LOCK, WTS_SESSION_UNLOCK,
        WTSRegisterSessionNotification, WTSUnRegisterSessionNotification,
    },
    UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
        TranslateMessage, WM_DESTROY, WM_QUIT, WNDCLASSW, WS_POPUP,
    },
};

const WM_WTSSESSION_CHANGE: u32 = 0x02B1;
const CLASS_NAME: &[u16] = &[
    84, 111, 105, 108, 101, 116, 66, 114, 101, 97, 107, 83, 99, 114, 101, 101, 110, 76, 111, 99,
    107, 0,
];

static EVENT_SENDER: OnceLock<UnboundedSender<bool>> = OnceLock::new();

unsafe extern "system" fn window_proc(
    window: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    if message == WM_WTSSESSION_CHANGE {
        let state = match wparam as u32 {
            WTS_SESSION_LOCK => Some(true),
            WTS_SESSION_UNLOCK => Some(false),
            _ => None,
        };
        if let Some(is_locked) = state {
            if let Some(sender) = EVENT_SENDER.get() {
                if sender.send(is_locked).is_err() {
                    log_error!("Screen lock event receiver has shut down.");
                }
            }
        }
    }

    if message == WM_DESTROY {
        return 0;
    }

    unsafe { DefWindowProcW(window, message, wparam, lparam) }
}

pub fn start(sender: UnboundedSender<bool>) {
    if EVENT_SENDER.set(sender).is_err() {
        log_error!("Windows screen lock listener was already started.");
        return;
    }

    std::thread::spawn(|| unsafe {
        let instance = GetModuleHandleW(null());
        if instance.is_null() {
            log_error!(
                "Could not get the Windows application module handle (error {}).",
                GetLastError()
            );
            return;
        }

        let window_class = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: CLASS_NAME.as_ptr(),
            ..zeroed()
        };
        if RegisterClassW(&window_class) == 0 {
            log_error!(
                "Could not register the Windows screen lock listener window (error {}).",
                GetLastError()
            );
            return;
        }

        let window = CreateWindowExW(
            0,
            CLASS_NAME.as_ptr(),
            CLASS_NAME.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut::<core::ffi::c_void>(),
            instance,
            null(),
        );
        if window.is_null() {
            log_error!(
                "Could not create the Windows screen lock listener window (error {}).",
                GetLastError()
            );
            return;
        }

        if WTSRegisterSessionNotification(window, NOTIFY_FOR_THIS_SESSION) == 0 {
            log_error!(
                "Could not register for Windows session lock events (error {}).",
                GetLastError()
            );
            return;
        }

        log_info!("Listening for Windows session lock notifications...");
        let mut message = zeroed();
        loop {
            let result = GetMessageW(&mut message, window, 0, 0);
            if result <= 0 {
                if result < 0 {
                    log_error!(
                        "Windows screen lock message loop failed (error {}).",
                        GetLastError()
                    );
                }
                break;
            }
            if message.message == WM_QUIT {
                break;
            }
            TranslateMessage(&message);
            DispatchMessageW(&message);
        }

        WTSUnRegisterSessionNotification(window);
    });
}
