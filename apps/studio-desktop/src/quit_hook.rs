//! Every macOS quit request (Cmd+Q, the Quit menu item, Dock > Quit, the quit
//! Apple event, logout and shutdown) reaches `NSApplication terminate:`, which
//! asks the application delegate `applicationShouldTerminate:`. winit's
//! delegate does not implement it, so this adds it: with unsaved changes the
//! termination is cancelled and the app shows its unsaved-changes window
//! instead. A cancelled logout or shutdown has to be started again.

use std::cell::{Cell, RefCell};

thread_local! {
    // All of this is only touched on the main thread, where AppKit calls the
    // delegate and eframe runs the frames.
    static UNSAVED: Cell<bool> = const { Cell::new(false) };
    static REQUESTED: Cell<bool> = const { Cell::new(false) };
    static CONTEXT: RefCell<Option<eframe::egui::Context>> = const { RefCell::new(None) };
}

/// Called at the end of every frame: would quitting now lose work? State only
/// changes inside frames, so the answer holds until the next one.
pub(crate) fn set_unsaved(unsaved: bool) {
    UNSAVED.set(unsaved);
}

/// True once after a quit was refused; the frame then asks the user.
pub(crate) fn take_quit_request() -> bool {
    REQUESTED.replace(false)
}

/// Hooks the running application's delegate. Call after the event loop exists.
#[cfg(target_os = "macos")]
pub(crate) fn install(ctx: &eframe::egui::Context) {
    use objc2::{runtime::AnyObject, MainThreadMarker};
    use objc2_app_kit::NSApplication;
    let Some(main_thread) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(main_thread);
    let Some(delegate) = app.delegate() else {
        return;
    };
    let delegate: &AnyObject = delegate.as_ref();
    if add_should_terminate(delegate.class()) {
        CONTEXT.set(Some(ctx.clone()));
    } else {
        eprintln!("Lopetuksen suojausta ei voitu asentaa sovellusdelegaattiin.");
    }
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn install(_: &eframe::egui::Context) {}

/// Adds `applicationShouldTerminate:` to `class`. False if it already has one.
#[cfg(target_os = "macos")]
fn add_should_terminate(class: &objc2::runtime::AnyClass) -> bool {
    use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
    use objc2_app_kit::NSApplicationTerminateReply;
    type ShouldTerminate =
        extern "C-unwind" fn(&AnyObject, Sel, &AnyObject) -> NSApplicationTerminateReply;
    // SAFETY: the function matches the delegate method's signature, the type
    // encoding says so (NSUInteger return; self, _cmd, sender), and
    // `class_addMethod` never replaces an existing implementation.
    unsafe {
        let imp = std::mem::transmute::<ShouldTerminate, Imp>(should_terminate);
        objc2::ffi::class_addMethod(
            class as *const AnyClass as *mut AnyClass,
            objc2::sel!(applicationShouldTerminate:),
            imp,
            c"Q@:@".as_ptr(),
        )
        .as_bool()
    }
}

#[cfg(target_os = "macos")]
extern "C-unwind" fn should_terminate(
    _: &objc2::runtime::AnyObject,
    _: objc2::runtime::Sel,
    _: &objc2::runtime::AnyObject,
) -> objc2_app_kit::NSApplicationTerminateReply {
    use objc2_app_kit::NSApplicationTerminateReply;
    if !UNSAVED.get() {
        return NSApplicationTerminateReply::TerminateNow;
    }
    REQUESTED.set(true);
    show_windows();
    CONTEXT.with_borrow(|ctx| {
        if let Some(ctx) = ctx {
            ctx.request_repaint();
        }
    });
    NSApplicationTerminateReply::TerminateCancel
}

/// The question must be visible: the app may be in the background, hidden or
/// minimized to the Dock.
#[cfg(target_os = "macos")]
fn show_windows() {
    use objc2::MainThreadMarker;
    use objc2_app_kit::NSApplication;
    let Some(main_thread) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(main_thread);
    app.unhide(None);
    for window in app.windows() {
        if window.isMiniaturized() {
            window.deminiaturize(None);
        }
    }
    // The cooperative `activate` may be refused while another app is in front.
    #[allow(deprecated)]
    app.activateIgnoringOtherApps(true);
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use objc2::{
        msg_send,
        rc::Retained,
        runtime::{AnyObject, ClassBuilder, NSObject},
        ClassType,
    };
    use objc2_app_kit::NSApplicationTerminateReply;

    #[test]
    fn the_delegate_method_refuses_to_quit_only_with_unsaved_work() {
        let class = ClassBuilder::new(c"KoetaQuitHookTestDelegate", NSObject::class())
            .unwrap()
            .register();
        assert!(add_should_terminate(class));
        assert!(!add_should_terminate(class), "never replaces a method");
        // SAFETY: `new` on an NSObject subclass, then the method added above.
        let delegate: Retained<AnyObject> = unsafe { msg_send![class, new] };
        let ask = || -> NSApplicationTerminateReply {
            let sender: &AnyObject = &delegate;
            unsafe { msg_send![&*delegate, applicationShouldTerminate: sender] }
        };

        set_unsaved(false);
        assert_eq!(ask(), NSApplicationTerminateReply::TerminateNow);
        assert!(!take_quit_request());

        set_unsaved(true);
        assert_eq!(ask(), NSApplicationTerminateReply::TerminateCancel);
        assert!(take_quit_request());
        assert!(!take_quit_request(), "one question per request");
    }
}
