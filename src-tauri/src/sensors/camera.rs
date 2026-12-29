use std::ffi::c_void;

#[repr(C)]
struct CmioObjectPropertyAddress {
    selector: u32,
    scope: u32,
    element: u32,
}

#[link(name = "CoreMediaIO", kind = "framework")]
extern "C" {
    fn CMIOObjectGetPropertyDataSize(
        object_id: u32,
        address: *const CmioObjectPropertyAddress,
        qualifier_size: u32,
        qualifier: *const c_void,
        size: *mut u32,
    ) -> i32;
    fn CMIOObjectGetPropertyData(
        object_id: u32,
        address: *const CmioObjectPropertyAddress,
        qualifier_size: u32,
        qualifier: *const c_void,
        size: u32,
        used: *mut u32,
        data: *mut c_void,
    ) -> i32;
}

const fn fourcc(s: &[u8; 4]) -> u32 {
    u32::from_be_bytes(*s)
}

const CMIO_OBJECT_SYSTEM_OBJECT: u32 = 1;
const CMIO_OBJECT_PROPERTY_SCOPE_GLOBAL: u32 = fourcc(b"glob");
const CMIO_OBJECT_PROPERTY_ELEMENT_MAIN: u32 = 0;
const CMIO_HARDWARE_PROPERTY_DEVICES: u32 = fourcc(b"devc");
const CMIO_DEVICE_PROPERTY_IS_RUNNING_SOMEWHERE: u32 = fourcc(b"goin");

pub fn camera_in_use() -> bool {
    unsafe {
        let addr = CmioObjectPropertyAddress {
            selector: CMIO_HARDWARE_PROPERTY_DEVICES,
            scope: CMIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
            element: CMIO_OBJECT_PROPERTY_ELEMENT_MAIN,
        };
        let mut size: u32 = 0;
        let status = CMIOObjectGetPropertyDataSize(
            CMIO_OBJECT_SYSTEM_OBJECT,
            &addr,
            0,
            std::ptr::null(),
            &mut size,
        );
        if status != 0 || size == 0 {
            return false;
        }
        let count = size / 4;
        let mut devices = vec![0u32; count as usize];
        let mut used: u32 = 0;
        let status = CMIOObjectGetPropertyData(
            CMIO_OBJECT_SYSTEM_OBJECT,
            &addr,
            0,
            std::ptr::null(),
            size,
            &mut used,
            devices.as_mut_ptr() as *mut c_void,
        );
        if status != 0 {
            return false;
        }
        for device in devices {
            let running_addr = CmioObjectPropertyAddress {
                selector: CMIO_DEVICE_PROPERTY_IS_RUNNING_SOMEWHERE,
                scope: CMIO_OBJECT_PROPERTY_SCOPE_GLOBAL,
                element: CMIO_OBJECT_PROPERTY_ELEMENT_MAIN,
            };
            let mut running: u32 = 0;
            let mut used: u32 = 0;
            let s = CMIOObjectGetPropertyData(
                device,
                &running_addr,
                0,
                std::ptr::null(),
                4,
                &mut used,
                &mut running as *mut u32 as *mut c_void,
            );
            if s == 0 && running != 0 {
                return true;
            }
        }
        false
    }
}
