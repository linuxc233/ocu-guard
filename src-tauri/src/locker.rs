use std::ffi::c_void;
use std::process::Command;
use std::sync::OnceLock;

const CGSESSION_PATHS: [&str; 2] = [
    "/System/Library/CoreServices/Menu Extras/User.menu/Contents/Resources/CGSession",
    "/System/Library/CoreServices/User.menu/Contents/Resources/CGSession",
];

const LOGIN_FRAMEWORK: &str =
    "/System/Library/PrivateFrameworks/login.framework/Versions/Current/login";

extern "C" {
    fn dlopen(filename: *const std::ffi::c_char, flag: i32) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const std::ffi::c_char) -> *mut c_void;
}

const RTLD_LAZY: i32 = 0x1;

type LockImmediateFn = unsafe extern "C" fn();

fn cached_lock_symbol() -> Option<LockImmediateFn> {
    static SYMBOL: OnceLock<Option<LockImmediateFn>> = OnceLock::new();
    *SYMBOL.get_or_init(|| unsafe {
        let handle = dlopen(
            c"/System/Library/PrivateFrameworks/login.framework/Versions/Current/login".as_ptr(),
            RTLD_LAZY,
        );
        if handle.is_null() {
            return None;
        }
        let symbol = dlsym(handle, c"SACLockScreenImmediate".as_ptr());
        if symbol.is_null() {
            return None;
        }
        Some(std::mem::transmute::<*mut c_void, LockImmediateFn>(symbol))
    })
}

fn private_lock() -> bool {
    let Some(lock) = cached_lock_symbol() else {
        return false;
    };
    unsafe { lock() };
    true
}

pub fn lock_screen() -> bool {
    if private_lock() {
        log::info!("screen locked via SACLockScreenImmediate");
        return true;
    }

    for path in CGSESSION_PATHS {
        if !std::path::Path::new(path).exists() {
            continue;
        }
        if let Ok(status) = Command::new(path).arg("-suspend").status() {
            if status.success() {
                log::info!("screen locked via CGSession");
                return true;
            }
        }
    }

    if let Ok(status) = Command::new("/usr/bin/pmset")
        .arg("displaysleepnow")
        .status()
    {
        if status.success() {
            log::warn!("CGSession unavailable, used pmset displaysleepnow");
            return true;
        }
    }

    log::error!(
        "all screen lock methods failed, framework={}",
        LOGIN_FRAMEWORK
    );
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lock_api_available() {
        unsafe {
            let handle = dlopen(
                c"/System/Library/PrivateFrameworks/login.framework/Versions/Current/login"
                    .as_ptr(),
                RTLD_LAZY,
            );
            assert!(!handle.is_null(), "login framework not loadable");
            let symbol = dlsym(handle, c"SACLockScreenImmediate".as_ptr());
            assert!(!symbol.is_null(), "SACLockScreenImmediate missing");
        }
    }
}
