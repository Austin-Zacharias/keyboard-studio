// AcerGamingFunction WMI 4-zone protocol constants (EnableAllZones / SetGamingRgbKb / SetGamingKBBacklight)
// referenced from RaptorSense (https://github.com/aaronparayil/RaptorSense).
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::core::{BSTR, HRESULT, PCWSTR, VARIANT};
use windows::Win32::Foundation::RPC_E_CHANGED_MODE;
use windows::Win32::System::Com::{
    COINIT_MULTITHREADED, CLSCTX_INPROC_SERVER, CoCreateInstance, CoInitializeEx,
    CoSetProxyBlanket, EOAC_NONE, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, SAFEARRAY,
};
use windows::Win32::System::Ole::{SafeArrayAccessData, SafeArrayCreateVector, SafeArrayUnaccessData};
use windows::Win32::System::Variant::{VT_ARRAY, VT_UI1};
use windows::Win32::System::Wmi::{
    IWbemClassObject, IWbemLocator, IWbemServices, WBEM_FLAG_FORWARD_ONLY,
    WBEM_FLAG_RETURN_IMMEDIATELY, WBEM_GENERIC_FLAG_TYPE, WBEM_INFINITE, WbemLocator,
};

const WBEM_E_ACCESS_DENIED: i32 = 0x80041003u32 as i32;
const ENABLE_ALL_ZONES: u64 = 0x08 | (0x0F << 40);
pub const ZONE_BITS: [u8; 4] = [0x01, 0x02, 0x04, 0x08];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcerProbeStatus {
    Connected,
    AccessDenied,
    NotPresent,
}

pub struct AcerWmiDevice {
    services: IWbemServices,
    instance_path: BSTR,
    in_sig: IWbemClassObject,
    kb_in_sig: Option<IWbemClassObject>,
    led_in_sig: Option<IWbemClassObject>,
    use_global_fallback: AtomicBool,
}

// Engine runs hardware I/O on a single dedicated thread after open()
unsafe impl Send for AcerWmiDevice {}

impl AcerWmiDevice {
    pub fn try_open() -> (Option<Self>, AcerProbeStatus) {
        unsafe {
            let hr = CoInitializeEx(None, COINIT_MULTITHREADED);
            if hr.is_err() && hr != RPC_E_CHANGED_MODE {
                return (None, AcerProbeStatus::NotPresent);
            }

            let Ok(locator): Result<IWbemLocator, _> =
                CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)
            else {
                return (None, AcerProbeStatus::NotPresent);
            };

            let Ok(services) = locator.ConnectServer(
                &BSTR::from("root\\wmi"),
                &BSTR::new(),
                &BSTR::new(),
                &BSTR::new(),
                0,
                &BSTR::new(),
                None,
            ) else {
                return (None, AcerProbeStatus::NotPresent);
            };

            let _ = CoSetProxyBlanket(
                &services,
                10, // RPC_C_AUTHN_WINNT
                0,  // RPC_C_AUTHZ_NONE
                PCWSTR::null(),
                RPC_C_AUTHN_LEVEL_CALL,
                RPC_C_IMP_LEVEL_IMPERSONATE,
                None,
                EOAC_NONE,
            );

            let enum_res = services.CreateInstanceEnum(
                &BSTR::from("AcerGamingFunction"),
                WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                None,
            );
            let enumerator = match enum_res {
                Ok(e) => e,
                Err(e) => {
                    if e.code() == HRESULT(WBEM_E_ACCESS_DENIED) {
                        return (None, AcerProbeStatus::AccessDenied);
                    }
                    return (None, AcerProbeStatus::NotPresent);
                }
            };

            let mut objs: [Option<IWbemClassObject>; 1] = [None];
            let mut returned = 0u32;
            let next_hr = enumerator.Next(WBEM_INFINITE, &mut objs, &mut returned);
            if next_hr.is_err() {
                if next_hr == HRESULT(WBEM_E_ACCESS_DENIED) {
                    return (None, AcerProbeStatus::AccessDenied);
                }
                return (None, AcerProbeStatus::NotPresent);
            }
            let Some(inst) = objs[0].take() else {
                return (None, AcerProbeStatus::NotPresent);
            };

            let mut path_var = VARIANT::default();
            if inst
                .Get(&BSTR::from("__PATH"), 0, &mut path_var, None, None)
                .is_err()
            {
                return (None, AcerProbeStatus::NotPresent);
            }
            let instance_path = BSTR::from(path_var.to_string());
            if instance_path.is_empty() {
                return (None, AcerProbeStatus::NotPresent);
            }

            let mut class_obj: Option<IWbemClassObject> = None;
            if services
                .GetObject(
                    &BSTR::from("AcerGamingFunction"),
                    WBEM_GENERIC_FLAG_TYPE(0),
                    None,
                    Some(&mut class_obj),
                    None,
                )
                .is_err()
            {
                return (None, AcerProbeStatus::NotPresent);
            }
            let Some(cls) = class_obj else {
                return (None, AcerProbeStatus::NotPresent);
            };

            let mut in_sig: Option<IWbemClassObject> = None;
            if cls
                .GetMethod(
                    &BSTR::from("SetGamingRgbKb"),
                    0,
                    &mut in_sig,
                    std::ptr::null_mut(),
                )
                .is_err()
            {
                return (None, AcerProbeStatus::NotPresent);
            }
            let Some(in_sig) = in_sig else {
                return (None, AcerProbeStatus::NotPresent);
            };

            let mut kb_in_sig: Option<IWbemClassObject> = None;
            let _ = cls.GetMethod(
                &BSTR::from("SetGamingKBBacklight"),
                0,
                &mut kb_in_sig,
                std::ptr::null_mut(),
            );

            let mut led_in_sig: Option<IWbemClassObject> = None;
            let _ = cls.GetMethod(
                &BSTR::from("SetGamingLED"),
                0,
                &mut led_in_sig,
                std::ptr::null_mut(),
            );

            let dev = Self {
                services,
                instance_path,
                in_sig,
                kb_in_sig,
                led_in_sig,
                use_global_fallback: AtomicBool::new(false),
            };
            // Match RaptorSense StaticFirstBacklight (byte[8]=3, byte[9]=1) + EnableAllZones so the EC
            // reliably wakes up after a cold reboot, then stream zones via SetGamingRgbKb.
            let _ = dev.set_backlight_raw([0, 0, 100, 0, 0, 0, 0, 0, 3, 1, 0, 0, 0, 0, 0, 0]);
            let _ = dev.enable_all_zones();

            (Some(dev), AcerProbeStatus::Connected)
        }
    }

    pub fn enable_all_zones(&self) -> bool {
        let Some(led_sig) = &self.led_in_sig else {
            return false;
        };
        unsafe {
            let Ok(in_params) = led_sig.SpawnInstance(0) else {
                return false;
            };
            let val = VARIANT::from(ENABLE_ALL_ZONES);
            if in_params.Put(&BSTR::from("gmInput"), 0, &val, 0).is_err() {
                let val_bstr = VARIANT::from(BSTR::from(ENABLE_ALL_ZONES.to_string()));
                if in_params.Put(&BSTR::from("gmInput"), 0, &val_bstr, 0).is_err() {
                    return false;
                }
            }
            let mut out_params: Option<IWbemClassObject> = None;
            self.services
                .ExecMethod(
                    &self.instance_path,
                    &BSTR::from("SetGamingLED"),
                    WBEM_GENERIC_FLAG_TYPE(0),
                    None,
                    &in_params,
                    Some(&mut out_params),
                    None,
                )
                .is_ok()
        }
    }

    pub fn set_backlight_raw(&self, payload: [u8; 16]) -> bool {
        let Some(kb_sig) = &self.kb_in_sig else {
            return false;
        };
        unsafe {
            let Ok(in_params) = kb_sig.SpawnInstance(0) else {
                return false;
            };
            let psa = SafeArrayCreateVector(VT_UI1, 0, 16);
            if psa.is_null() {
                return false;
            }
            let mut raw_ptr: *mut c_void = std::ptr::null_mut();
            if SafeArrayAccessData(psa, &mut raw_ptr).is_err() {
                return false;
            }
            std::ptr::copy_nonoverlapping(payload.as_ptr(), raw_ptr as *mut u8, 16);
            let _ = SafeArrayUnaccessData(psa);

            #[repr(C)]
            struct RawVariantArray {
                vt: u16,
                r1: u16,
                r2: u16,
                r3: u16,
                parray: *mut SAFEARRAY,
                pad: usize,
            }
            let mut var = VARIANT::default();
            let raw = &mut *(&mut var as *mut VARIANT as *mut RawVariantArray);
            raw.vt = VT_ARRAY.0 | VT_UI1.0;
            raw.parray = psa;

            if in_params.Put(&BSTR::from("gmInput"), 0, &var, 0).is_err() {
                return false;
            }
            let mut out_params: Option<IWbemClassObject> = None;
            self.services
                .ExecMethod(
                    &self.instance_path,
                    &BSTR::from("SetGamingKBBacklight"),
                    WBEM_GENERIC_FLAG_TYPE(0),
                    None,
                    &in_params,
                    Some(&mut out_params),
                    None,
                )
                .is_ok()
        }
    }

    pub fn set_backlight_mode(
        &self,
        mode: u8,
        speed: u8,
        brightness: u8,
        r: u8,
        g: u8,
        b: u8,
    ) -> bool {
        // Match RaptorSense EffectBacklight / StaticBacklight layout: byte[9] = 1 enables backlight apply
        let payload: [u8; 16] = if mode == 0 {
            [0, 0, brightness.min(100), 0, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0]
        } else {
            [mode, speed, brightness.min(100), 0, 0, r, g, b, 0, 1, 0, 0, 0, 0, 0, 0]
        };
        self.set_backlight_raw(payload)
    }

    pub fn set_zone_rgb(&self, zone_bit: u8, r: u8, g: u8, b: u8) -> bool {
        unsafe {
            let Ok(in_params) = self.in_sig.SpawnInstance(0) else {
                return false;
            };
            let packed: u64 =
                ((b as u64) << 24) | ((g as u64) << 16) | ((r as u64) << 8) | (zone_bit as u64);
            let val_u64 = VARIANT::from(packed);
            if in_params.Put(&BSTR::from("gmInput"), 0, &val_u64, 0).is_err() {
                let val_bstr = VARIANT::from(BSTR::from(packed.to_string()));
                if in_params.Put(&BSTR::from("gmInput"), 0, &val_bstr, 0).is_err() {
                    return false;
                }
            }
            let mut out_params: Option<IWbemClassObject> = None;
            if self
                .services
                .ExecMethod(
                    &self.instance_path,
                    &BSTR::from("SetGamingRgbKb"),
                    WBEM_GENERIC_FLAG_TYPE(0),
                    None,
                    &in_params,
                    Some(&mut out_params),
                    None,
                )
                .is_err()
            {
                return false;
            }
            if let Some(out) = out_params {
                let mut ret_var = VARIANT::default();
                if out
                    .Get(&BSTR::from("gmOutput"), 0, &mut ret_var, None, None)
                    .is_ok()
                {
                    let s = ret_var.to_string();
                    if !s.is_empty() && s != "0" {
                        return false;
                    }
                }
            }
            true
        }
    }

    pub fn set_all_zones(&self, zones: [[u8; 3]; 4]) -> bool {
        let mut ok = true;
        for (i, rgb) in zones.iter().enumerate() {
            if !self.set_zone_rgb(ZONE_BITS[i], rgb[0], rgb[1], rgb[2]) {
                ok = false;
            }
        }
        if ok {
            self.use_global_fallback.store(false, Ordering::Relaxed);
            return true;
        }
        // Retry wake-up once on failure instead of permanently latching off 4-zone mode
        if !self.use_global_fallback.swap(true, Ordering::Relaxed) {
            let _ = self.set_backlight_raw([0, 0, 100, 0, 0, 0, 0, 0, 3, 1, 0, 0, 0, 0, 0, 0]);
            let _ = self.enable_all_zones();
        }
        false
    }
}

#[allow(dead_code)]
fn _unused_ptr_check(_p: *const c_void) {}
