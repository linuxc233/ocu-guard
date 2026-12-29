use std::ffi::c_void;
use std::sync::{Mutex, OnceLock};

use core_foundation::base::{CFGetTypeID, CFType, TCFType};
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::{CFDictionary, CFDictionaryRef};
use core_foundation::number::CFNumber;
use core_foundation::string::CFString;

const MAX_DISPLAYS: u32 = 16;
const K_DISPLAY_MODE_TELEVISION_FLAG: u32 = 0x0010_0000;
const RTLD_LAZY: i32 = 0x1;

#[repr(C)]
#[derive(Debug, Clone, Copy, Default)]
struct CGSize {
    width: f64,
    height: f64,
}

#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGGetOnlineDisplayList(max_displays: u32, displays: *mut u32, count: *mut u32) -> i32;
    fn CGDisplayIsBuiltin(display: u32) -> u32;
    fn CGDisplayIsInMirrorSet(display: u32) -> u32;
    fn CGDisplayVendorNumber(display: u32) -> u32;
    fn CGDisplayModelNumber(display: u32) -> u32;
    fn CGDisplaySerialNumber(display: u32) -> u32;
    fn CGDisplayScreenSize(display: u32) -> CGSize;
    fn CGDisplayCopyDisplayMode(display: u32) -> *const c_void;
    fn CGDisplayModeGetIOFlags(mode: *const c_void) -> u32;
    fn CGDisplayModeRelease(mode: *const c_void);
}

extern "C" {
    fn dlopen(filename: *const std::ffi::c_char, flag: i32) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const std::ffi::c_char) -> *mut c_void;
}

type CoreDisplayCreateInfoDictFn = unsafe extern "C" fn(u32) -> CFDictionaryRef;

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct ExternalDisplayInfo {
    pub display_id: u32,
    pub name: String,
    pub code: String,
    pub is_tv: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DisplayInfo {
    pub count: u32,
    pub external_display: bool,
    pub mirroring: bool,
    pub external_displays: Vec<ExternalDisplayInfo>,
}

#[derive(Debug, Clone, Default)]
struct DisplayProfile {
    name: Option<String>,
    width_mm: f64,
    height_mm: f64,
    mode_tv_flag: bool,
    is_television_flag: bool,
    supports_underscan: bool,
    is_hdmi_sink: bool,
    is_airplay: bool,
    is_presentation_display: bool,
    display_icon: Option<String>,
}

type CacheKey = Vec<(u32, bool)>;
static DISPLAY_CACHE: Mutex<Option<(CacheKey, DisplayInfo)>> = Mutex::new(None);

fn core_display_create_info_dict() -> Option<CoreDisplayCreateInfoDictFn> {
    static SYMBOL: OnceLock<Option<CoreDisplayCreateInfoDictFn>> = OnceLock::new();
    *SYMBOL.get_or_init(|| unsafe {
        let handle = dlopen(
            c"/System/Library/Frameworks/CoreDisplay.framework/CoreDisplay".as_ptr(),
            RTLD_LAZY,
        );
        if handle.is_null() {
            return None;
        }
        let sym = dlsym(handle, c"CoreDisplay_DisplayCreateInfoDictionary".as_ptr());
        if sym.is_null() {
            return None;
        }
        Some(std::mem::transmute::<*mut c_void, CoreDisplayCreateInfoDictFn>(sym))
    })
}

pub fn info() -> DisplayInfo {
    let mut displays = [0u32; MAX_DISPLAYS as usize];
    let mut count: u32 = 0;
    let ok = unsafe { CGGetOnlineDisplayList(MAX_DISPLAYS, displays.as_mut_ptr(), &mut count) };
    if ok != 0 {
        return DisplayInfo {
            count: 1,
            ..DisplayInfo::default()
        };
    }

    let n = count.min(MAX_DISPLAYS) as usize;
    let mut cache_key = Vec::with_capacity(n);
    let mut external_display = false;
    let mut mirroring = false;

    for &display in &displays[..n] {
        let is_mirror = unsafe { CGDisplayIsInMirrorSet(display) } != 0;
        if is_mirror {
            mirroring = true;
        }
        if unsafe { CGDisplayIsBuiltin(display) } == 0 {
            external_display = true;
            cache_key.push((display, is_mirror));
        }
    }
    cache_key.sort_unstable();

    if !external_display {
        let result = DisplayInfo {
            count,
            external_display: false,
            mirroring,
            external_displays: Vec::new(),
        };
        if let Ok(mut guard) = DISPLAY_CACHE.lock() {
            *guard = Some((cache_key, result.clone()));
        }
        return result;
    }

    if let Ok(guard) = DISPLAY_CACHE.lock() {
        if let Some((cached_key, cached_info)) = guard.as_ref() {
            if *cached_key == cache_key && cached_info.count == count {
                return cached_info.clone();
            }
        }
    }

    let mut external_displays = Vec::with_capacity(cache_key.len());

    for &(display, _) in &cache_key {
        let profile = inspect_display(display);
        let is_tv = classify_tv(&profile);
        let vendor = unsafe { CGDisplayVendorNumber(display) };
        let model = unsafe { CGDisplayModelNumber(display) };
        let serial = unsafe { CGDisplaySerialNumber(display) };
        let code = format!("{vendor:04x}:{model:04x}:{serial:x}");
        let name = profile
            .name
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| {
                if is_tv {
                    "外接电视".to_string()
                } else {
                    "外接显示器".to_string()
                }
            });
        external_displays.push(ExternalDisplayInfo {
            display_id: display,
            name,
            code,
            is_tv,
        });
    }

    let result = DisplayInfo {
        count,
        external_display,
        mirroring,
        external_displays,
    };

    if let Ok(mut guard) = DISPLAY_CACHE.lock() {
        *guard = Some((cache_key, result.clone()));
    }
    result
}

pub fn matches_workstation_code(code: &str, locked_codes: &[String]) -> bool {
    let code_lower = code.trim().to_ascii_lowercase();
    if code_lower.is_empty() {
        return false;
    }
    let vendor_model = code_lower
        .rsplit_once(':')
        .map(|(prefix, _)| prefix)
        .unwrap_or(code_lower.as_str());
    locked_codes.iter().any(|entry| {
        let target = entry.trim().to_ascii_lowercase();
        !target.is_empty() && (target == code_lower || target == vendor_model)
    })
}

fn inspect_display(display: u32) -> DisplayProfile {
    let mut profile = DisplayProfile::default();

    let size = unsafe { CGDisplayScreenSize(display) };
    if size.width.is_finite() && size.width > 0.0 && size.height.is_finite() && size.height > 0.0 {
        profile.width_mm = size.width;
        profile.height_mm = size.height;
    }

    unsafe {
        let mode = CGDisplayCopyDisplayMode(display);
        if !mode.is_null() {
            let flags = CGDisplayModeGetIOFlags(mode);
            profile.mode_tv_flag = (flags & K_DISPLAY_MODE_TELEVISION_FLAG) != 0;
            CGDisplayModeRelease(mode);
        }
    }

    if let Some(create_info_dict) = core_display_create_info_dict() {
        let raw_dict = unsafe { create_info_dict(display) };
        if !raw_dict.is_null() {
            let dict: CFDictionary<CFString, CFType> =
                unsafe { CFDictionary::wrap_under_create_rule(raw_dict) };

            profile.supports_underscan = dict_bool(&dict, "DisplaySupportsUnderscan");
            profile.is_television_flag = dict_bool(&dict, "IODisplayIsTelevision");
            profile.is_hdmi_sink = dict_bool(&dict, "IODisplayIsHDMISink");
            profile.is_airplay = dict_bool(&dict, "kCGDisplayIsAirPlay");
            profile.is_presentation_display = dict_bool(&dict, "kCGDisplayIsPresentationDisplay");
            profile.display_icon = dict_string(&dict, "display-icon");
            profile.name = dict_localized_product_name(&dict);

            if profile.width_mm <= 0.0 || profile.height_mm <= 0.0 {
                if let (Some(w), Some(h)) = (
                    dict_f64(&dict, "DisplayHorizontalImageSize"),
                    dict_f64(&dict, "DisplayVerticalImageSize"),
                ) {
                    if w > 0.0 && h > 0.0 {
                        profile.width_mm = w;
                        profile.height_mm = h;
                    }
                }
            }
        }
    }

    profile
}

fn dict_bool(dict: &CFDictionary<CFString, CFType>, key: &str) -> bool {
    let cf_key = CFString::new(key);
    let Some(val) = dict.find(&cf_key) else {
        return false;
    };
    if let Some(b) = val.downcast::<CFBoolean>() {
        return bool::from(b);
    }
    if let Some(n) = val.downcast::<CFNumber>() {
        if let Some(i) = n.to_i64() {
            return i != 0;
        }
        if let Some(f) = n.to_f64() {
            return f != 0.0;
        }
    }
    false
}

fn dict_f64(dict: &CFDictionary<CFString, CFType>, key: &str) -> Option<f64> {
    let cf_key = CFString::new(key);
    let val = dict.find(&cf_key)?;
    let n = val.downcast::<CFNumber>()?;
    n.to_f64().or_else(|| n.to_i64().map(|v| v as f64))
}

fn dict_string(dict: &CFDictionary<CFString, CFType>, key: &str) -> Option<String> {
    let cf_key = CFString::new(key);
    let val = dict.find(&cf_key)?;
    val.downcast::<CFString>().map(|s| s.to_string())
}

fn dict_localized_product_name(dict: &CFDictionary<CFString, CFType>) -> Option<String> {
    let cf_key = CFString::new("DisplayProductName");
    let val = dict.find(&cf_key)?;
    if let Some(direct) = val.downcast::<CFString>() {
        let s = direct.to_string();
        return (!s.trim().is_empty()).then_some(s);
    }
    let type_id = unsafe { CFGetTypeID(val.as_CFTypeRef()) };
    if type_id != CFDictionary::<CFString, CFType>::type_id() {
        return None;
    }
    let names: CFDictionary<CFString, CFType> =
        unsafe { CFDictionary::wrap_under_get_rule(val.as_CFTypeRef() as CFDictionaryRef) };
    for locale in ["zh_CN", "en_US", "en_GB"] {
        if let Some(name) = dict_string(&names, locale) {
            if !name.trim().is_empty() {
                return Some(name);
            }
        }
    }
    let (_, values) = names.get_keys_and_values();
    for raw in values {
        if raw.is_null() {
            continue;
        }
        let item = unsafe { CFType::wrap_under_get_rule(raw) };
        if let Some(s) = item.downcast::<CFString>() {
            let text = s.to_string();
            if !text.trim().is_empty() {
                return Some(text);
            }
        }
    }
    None
}

fn diagonal_inches(width_mm: f64, height_mm: f64) -> f64 {
    if width_mm > 0.0 && height_mm > 0.0 {
        (width_mm * width_mm + height_mm * height_mm).sqrt() / 25.4
    } else {
        0.0
    }
}

fn is_sidecar_or_ipad(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    lower.contains("ipad") || lower.contains("sidecar")
}

fn name_looks_like_pc_monitor(name: &str) -> bool {
    let lower = name.to_ascii_lowercase();
    const MONITOR_HINTS: &[&str] = &[
        "dell",
        "ultrasharp",
        "ultrafine",
        "studio display",
        "pro display",
        "eizo",
        "monitor",
        "mateview",
        "odyssey",
        "thinkvision",
        "proart",
        "predator",
        "rog ",
        "benq pd",
        "benq sw",
        "benq ew",
        "显示器",
    ];
    MONITOR_HINTS.iter().any(|k| lower.contains(k))
}

fn name_looks_like_tv(name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() || is_sidecar_or_ipad(trimmed) {
        return false;
    }
    let lower = trimmed.to_ascii_lowercase();

    const SUBSTRINGS: &[&str] = &[
        "television",
        "smart tv",
        "android tv",
        "apple tv",
        "oled tv",
        "mini led tv",
        "laser tv",
        "qled",
        "mi tv",
        "xiaomi tv",
        "redmi tv",
        "lg tv",
        "sony tv",
        "samsung tv",
        "huawei tv",
        "tcl tv",
        "电视",
        "智慧屏",
        "会议平板",
        "投影",
        "希沃",
        "海信",
        "创维",
        "康佳",
        "长虹",
        "酷开",
    ];
    if SUBSTRINGS.iter().any(|k| lower.contains(k)) {
        return true;
    }

    const EXACT_WORDS: &[&str] = &[
        "tv",
        "mitv",
        "bravia",
        "hisense",
        "skyworth",
        "changhong",
        "konka",
        "vizio",
        "roku",
        "coocaa",
        "vidda",
        "maxhub",
        "ideahub",
        "seewo",
        "newline",
        "projector",
        "airplay",
    ];
    lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .any(|word| EXACT_WORDS.contains(&word))
}

fn classify_tv(profile: &DisplayProfile) -> bool {
    let name = profile.name.as_deref().unwrap_or("");
    if is_sidecar_or_ipad(name) {
        return false;
    }

    if profile.mode_tv_flag || profile.is_television_flag || profile.is_presentation_display {
        return true;
    }

    if let Some(icon) = profile.display_icon.as_deref() {
        let icon_lower = icon.to_ascii_lowercase();
        if icon_lower.contains("television")
            || icon_lower
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|part| part == "tv")
        {
            return true;
        }
    }

    let diag = diagonal_inches(profile.width_mm, profile.height_mm);
    let min_side = profile.width_mm.min(profile.height_mm);
    let aspect = if min_side > 0.0 {
        profile.width_mm.max(profile.height_mm) / min_side
    } else {
        0.0
    };

    if profile.is_airplay && (diag == 0.0 || diag >= 15.0) {
        return true;
    }

    if profile.supports_underscan && (diag == 0.0 || diag >= 28.0) {
        return true;
    }

    if name_looks_like_tv(name) {
        return true;
    }

    // Standard 16:9 / 16:10 large screens (48"+, excluding super-ultrawide monitors like 49" 32:9)
    if diag >= 48.0 && min_side >= 540.0 && aspect <= 2.2 {
        return true;
    }

    // 42"-47" HDMI TVs (excluding known PC desktop monitors)
    if profile.is_hdmi_sink
        && diag >= 42.0
        && min_side >= 500.0
        && aspect <= 2.2
        && !name_looks_like_pc_monitor(name)
    {
        return true;
    }

    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regular_desktop_monitors_are_not_tv() {
        let aoc_24 = DisplayProfile {
            name: Some("24T1W1G5".into()),
            width_mm: 530.0,
            height_mm: 301.0,
            is_hdmi_sink: true,
            display_icon: Some("public.display".into()),
            ..DisplayProfile::default()
        };
        assert!(!classify_tv(&aoc_24));

        let dell_27 = DisplayProfile {
            name: Some("DELL U2723QE".into()),
            width_mm: 600.0,
            height_mm: 340.0,
            is_hdmi_sink: true,
            ..DisplayProfile::default()
        };
        assert!(!classify_tv(&dell_27));

        let mi_monitor = DisplayProfile {
            name: Some("Mi Monitor".into()),
            width_mm: 600.0,
            height_mm: 340.0,
            is_hdmi_sink: true,
            ..DisplayProfile::default()
        };
        assert!(!classify_tv(&mi_monitor));

        // 49" 32:9 super-ultrawide desktop monitor must NOT be classified as TV
        let ultrawide_49 = DisplayProfile {
            name: Some("Odyssey G9".into()),
            width_mm: 1193.0,
            height_mm: 336.0,
            is_hdmi_sink: true,
            ..DisplayProfile::default()
        };
        assert!(!classify_tv(&ultrawide_49));

        // Dell 43" desktop monitor must NOT be classified as TV
        let dell_43 = DisplayProfile {
            name: Some("DELL U4323QE".into()),
            width_mm: 941.0,
            height_mm: 529.0,
            is_hdmi_sink: true,
            ..DisplayProfile::default()
        };
        assert!(!classify_tv(&dell_43));

        // Sidecar iPad must NOT be classified as TV
        let sidecar = DisplayProfile {
            name: Some("iPad Pro".into()),
            is_airplay: true,
            width_mm: 262.0,
            height_mm: 196.0,
            ..DisplayProfile::default()
        };
        assert!(!classify_tv(&sidecar));
    }

    #[test]
    fn tvs_are_detected_by_flags_name_or_size() {
        let mode_flag_tv = DisplayProfile {
            name: Some("HDMI Display".into()),
            mode_tv_flag: true,
            ..DisplayProfile::default()
        };
        assert!(classify_tv(&mode_flag_tv));

        let underscan_tv = DisplayProfile {
            name: Some("SONY".into()),
            width_mm: 930.0,
            height_mm: 520.0,
            supports_underscan: true,
            is_hdmi_sink: true,
            ..DisplayProfile::default()
        };
        assert!(classify_tv(&underscan_tv));

        let airplay_tv = DisplayProfile {
            name: Some("Meeting Room".into()),
            is_airplay: true,
            ..DisplayProfile::default()
        };
        assert!(classify_tv(&airplay_tv));

        for tv_name in [
            "SONY TV *00",
            "LG TV SSCR2",
            "MiTV-MSSP3",
            "Hisense 65E3F",
            "MAXHUB V6",
            "华为智慧屏",
            "会议室电视",
            "BRAVIA 4K VH2",
        ] {
            let named = DisplayProfile {
                name: Some(tv_name.into()),
                ..DisplayProfile::default()
            };
            assert!(classify_tv(&named), "expected TV for name: {tv_name}");
        }

        // Generic 55" HDMI TV with no TV flags or brand name
        let generic_55_tv = DisplayProfile {
            name: Some("HDMI-1".into()),
            width_mm: 1218.0,
            height_mm: 685.0,
            is_hdmi_sink: true,
            ..DisplayProfile::default()
        };
        assert!(classify_tv(&generic_55_tv));

        // EDID placeholder 1600x900mm (72.3") common on conference TVs
        let edid_placeholder_tv = DisplayProfile {
            name: Some("Generic Display".into()),
            width_mm: 1600.0,
            height_mm: 900.0,
            is_hdmi_sink: true,
            ..DisplayProfile::default()
        };
        assert!(classify_tv(&edid_placeholder_tv));
    }

    #[test]
    fn workstation_code_matching() {
        let locked = vec!["05e3:2401:38".into(), "05e3:2401:111".into()];
        assert!(matches_workstation_code("05e3:2401:38", &locked));
        assert!(matches_workstation_code("05E3:2401:111", &locked));
        assert!(!matches_workstation_code("05e3:2401:999", &locked));

        let prefix_locked = vec!["05e3:2401".into()];
        assert!(matches_workstation_code("05e3:2401:38", &prefix_locked));
        assert!(!matches_workstation_code("10ac:4123:1", &prefix_locked));
    }
}
