use coreaudio_sys::*;

fn devices() -> Vec<AudioDeviceID> {
    unsafe {
        let addr = AudioObjectPropertyAddress {
            mSelector: kAudioHardwarePropertyDevices,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain,
        };
        let mut size: u32 = 0;
        let status = AudioObjectGetPropertyDataSize(
            kAudioObjectSystemObject,
            &addr,
            0,
            std::ptr::null(),
            &mut size,
        );
        if status != 0 || size == 0 {
            return Vec::new();
        }
        let count = size / std::mem::size_of::<AudioDeviceID>() as u32;
        let mut out = vec![0 as AudioDeviceID; count as usize];
        let mut data_size = size;
        let status = AudioObjectGetPropertyData(
            kAudioObjectSystemObject,
            &addr,
            0,
            std::ptr::null(),
            &mut data_size,
            out.as_mut_ptr() as *mut _,
        );
        if status != 0 {
            return Vec::new();
        }
        out
    }
}

fn has_scope(device: AudioDeviceID, scope: u32) -> bool {
    unsafe {
        let addr = AudioObjectPropertyAddress {
            mSelector: kAudioDevicePropertyStreams,
            mScope: scope,
            mElement: kAudioObjectPropertyElementMain,
        };
        let mut size: u32 = 0;
        let status = AudioObjectGetPropertyDataSize(device, &addr, 0, std::ptr::null(), &mut size);
        status == 0 && size > 0
    }
}

fn is_running(device: AudioDeviceID) -> bool {
    unsafe {
        let addr = AudioObjectPropertyAddress {
            mSelector: kAudioDevicePropertyDeviceIsRunningSomewhere,
            mScope: kAudioObjectPropertyScopeGlobal,
            mElement: kAudioObjectPropertyElementMain,
        };
        let mut running: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let status = AudioObjectGetPropertyData(
            device,
            &addr,
            0,
            std::ptr::null(),
            &mut size,
            &mut running as *mut u32 as *mut _,
        );
        status == 0 && running != 0
    }
}

/// Single CoreAudio device enumeration returning `(mic_in_use, output_active)`.
/// Checks `is_running` first so idle devices skip stream-scope IPC queries.
pub fn status() -> (bool, bool) {
    let mut mic = false;
    let mut output = false;
    for device in devices() {
        if !is_running(device) {
            continue;
        }
        if !mic && has_scope(device, kAudioObjectPropertyScopeInput) {
            mic = true;
        }
        if !output && has_scope(device, kAudioObjectPropertyScopeOutput) {
            output = true;
        }
        if mic && output {
            break;
        }
    }
    (mic, output)
}

#[cfg(test)]
pub fn mic_in_use() -> bool {
    status().0
}

#[cfg(test)]
pub fn output_active() -> bool {
    status().1
}
