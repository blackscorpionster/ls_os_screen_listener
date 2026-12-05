#[macro_use]
mod logging;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "windows")]
mod windows;

#[cfg(target_os = "linux")]
pub fn start(sender: tokio::sync::mpsc::UnboundedSender<bool>) {
    linux::start(sender);
}

#[cfg(target_os = "macos")]
pub fn start(sender: tokio::sync::mpsc::UnboundedSender<bool>) {
    macos::start(sender);
}

#[cfg(target_os = "windows")]
pub fn start(sender: tokio::sync::mpsc::UnboundedSender<bool>) {
    windows::start(sender);
}

#[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
pub fn start(_sender: tokio::sync::mpsc::UnboundedSender<bool>) {
    log_error!("Screen lock detection is not supported on this platform.");
}
