//! macOS handles Cmd+Q in its application menu, before the window sees the
//! key, and the menu item quits at once. This points the "Quit" item at the
//! key window's close instead, which winit reports as a close request, so Cmd+Q
//! goes through the same unsaved-changes window as the close button.

/// Redirects the Quit menu item. Returns true once the item was found and
/// changed (or on platforms that need no change); call again while false.
#[cfg(target_os = "macos")]
pub(crate) fn redirect_quit_to_close() -> bool {
    use objc2::{sel, MainThreadMarker};
    use objc2_app_kit::NSApplication;
    let Some(main_thread) = MainThreadMarker::new() else {
        return false;
    };
    let app = NSApplication::sharedApplication(main_thread);
    let Some(menu_bar) = app.mainMenu() else {
        return false;
    };
    let Some(app_item) = menu_bar.itemAtIndex(0) else {
        return false;
    };
    let Some(app_menu) = app_item.submenu() else {
        return false;
    };
    for item in app_menu.itemArray() {
        if item.keyEquivalent().to_string() == "q" {
            // SAFETY: `performClose:` is a standard NSWindow action; a nil
            // target sends it down the responder chain to the key window.
            unsafe {
                item.setTarget(None);
                item.setAction(Some(sel!(performClose:)));
            }
            return true;
        }
    }
    false
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn redirect_quit_to_close() -> bool {
    true
}
