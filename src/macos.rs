use objc::{
    class,
    declare::ClassDecl,
    msg_send,
    runtime::{Class, Object, Sel},
    sel, sel_impl,
};
use std::sync::OnceLock;
use tokio::sync::mpsc::UnboundedSender;

static EVENT_SENDER: OnceLock<UnboundedSender<bool>> = OnceLock::new();

extern "C" fn screen_locked(_this: &mut Object, _selector: Sel, _notification: *mut Object) {
    send_state(true);
}

extern "C" fn screen_unlocked(_this: &mut Object, _selector: Sel, _notification: *mut Object) {
    send_state(false);
}

fn send_state(is_locked: bool) {
    if let Some(sender) = EVENT_SENDER.get() {
        if sender.send(is_locked).is_err() {
            log_error!("Screen lock event receiver has shut down.");
        }
    }
}

fn observer_class() -> &'static Class {
    let mut declaration = ClassDecl::new("ToiletBreakScreenLockObserver", class!(NSObject))
        .expect("screen lock observer class is already registered");
    unsafe {
        declaration.add_method(
            sel!(screenLocked:),
            screen_locked as extern "C" fn(&mut Object, Sel, *mut Object),
        );
        declaration.add_method(
            sel!(screenUnlocked:),
            screen_unlocked as extern "C" fn(&mut Object, Sel, *mut Object),
        );
    }
    declaration.register()
}

pub fn start(sender: UnboundedSender<bool>) {
    if EVENT_SENDER.set(sender).is_err() {
        log_error!("macOS screen lock listener was already started.");
        return;
    }

    std::thread::spawn(|| unsafe {
        let _pool: *mut Object = msg_send![class!(NSAutoreleasePool), new];
        let center: *mut Object = msg_send![class!(NSDistributedNotificationCenter), defaultCenter];
        let observer: *mut Object = msg_send![observer_class(), new];

        let locked_name = b"com.apple.screenIsLocked\0";
        let unlocked_name = b"com.apple.screenIsUnlocked\0";
        let locked_ns_name: *mut Object =
            msg_send![class!(NSString), stringWithUTF8String: locked_name.as_ptr()];
        let unlocked_ns_name: *mut Object =
            msg_send![class!(NSString), stringWithUTF8String: unlocked_name.as_ptr()];

        let _: () = msg_send![
            center,
            addObserver: observer
            selector: sel!(screenLocked:)
            name: locked_ns_name
            object: std::ptr::null_mut::<Object>()
        ];
        let _: () = msg_send![
            center,
            addObserver: observer
            selector: sel!(screenUnlocked:)
            name: unlocked_ns_name
            object: std::ptr::null_mut::<Object>()
        ];

        log_info!("Listening for macOS screen lock notifications...");
        CFRunLoopRun();
    });
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFRunLoopRun();
}
