use objc2::rc::autoreleasepool;
use objc2_app_kit::NSWorkspace;

pub fn frontmost_bundle_id() -> Option<String> {
    autoreleasepool(|_| {
        let workspace = NSWorkspace::sharedWorkspace();
        if let Some(app) = workspace.frontmostApplication() {
            if let Some(bundle) = app.bundleIdentifier() {
                return Some(bundle.to_string());
            }
        }
        None
    })
}

pub fn any_running_matches<F>(mut predicate: F) -> bool
where
    F: FnMut(&str) -> bool,
{
    autoreleasepool(|_| {
        let workspace = NSWorkspace::sharedWorkspace();
        let apps = workspace.runningApplications();
        for app in apps.iter() {
            if let Some(bundle) = app.bundleIdentifier() {
                let id = bundle.to_string();
                if predicate(&id) {
                    return true;
                }
            }
        }
        false
    })
}

#[cfg(test)]
pub fn running_bundle_ids() -> Vec<String> {
    autoreleasepool(|_| {
        let workspace = NSWorkspace::sharedWorkspace();
        let apps = workspace.runningApplications();
        let mut out = Vec::with_capacity(apps.count());
        for app in apps.iter() {
            if let Some(bundle) = app.bundleIdentifier() {
                out.push(bundle.to_string());
            }
        }
        out
    })
}
