//! IVRSettings: SteamVR's settings store (`steamvr.vrsettings` layered
//! over each driver's defaults). Reads give the value in effect; writes
//! go to the user's file, which SteamVR saves.

use crate::sys;
use crate::{OpenVr, OpenVrError};
use std::ffi::CString;

pub struct VrSettings<'a> {
    table: *const sys::IVRSettingsFnTable,
    _parent: std::marker::PhantomData<&'a OpenVr>,
}

impl OpenVr {
    pub fn settings(&self) -> Result<VrSettings<'_>, OpenVrError> {
        let ptr = self.interface(sys::IVRSettings_FnTable_Version)?;
        Ok(VrSettings {
            table: ptr as *const _,
            _parent: std::marker::PhantomData,
        })
    }
}

impl VrSettings<'_> {
    fn t(&self) -> &sys::IVRSettingsFnTable {
        // SAFETY: the runtime's table, valid while OpenVr lives.
        unsafe { &*self.table }
    }

    /// Run `f` with both names as C strings and an error out-parameter;
    /// `None` when a name has a nul byte or SteamVR reports an error.
    fn call<R>(
        section: &str,
        key: &str,
        f: impl FnOnce(*const std::os::raw::c_char, *const std::os::raw::c_char, *mut i32) -> R,
    ) -> Option<R> {
        let (s, k) = (CString::new(section).ok()?, CString::new(key).ok()?);
        let mut err = sys::EVRSettingsError_None;
        let r = f(s.as_ptr(), k.as_ptr(), &mut err);
        (err == sys::EVRSettingsError_None).then_some(r)
    }

    /// The value in effect (user's or the default); `None` if unknown.
    pub fn get_bool(&self, section: &str, key: &str) -> Option<bool> {
        // SAFETY: slot 5; the strings outlive the call.
        Self::call(section, key, |s, k, e| unsafe {
            (self.t().GetBool)(s, k, e)
        })
    }

    /// Like [`Self::get_bool`], but a setting nobody set and SteamVR has
    /// no default for reads as `default`. PC SteamVR ships no default for
    /// `steamvr/disableChaperone` (the Steam Frame's does), so "Turn off
    /// the boundary" read nothing there and never wrote it (owner).
    pub fn get_bool_or(&self, section: &str, key: &str, default: bool) -> Option<bool> {
        let (s, k) = (CString::new(section).ok()?, CString::new(key).ok()?);
        let mut err = sys::EVRSettingsError_None;
        // SAFETY: slot 5; the strings outlive the call.
        let v = unsafe { (self.t().GetBool)(s.as_ptr(), k.as_ptr(), &mut err) };
        match err {
            sys::EVRSettingsError_None => Some(v),
            sys::EVRSettingsError_UnsetSettingHasNoDefault => Some(default),
            _ => None,
        }
    }

    pub fn get_i32(&self, section: &str, key: &str) -> Option<i32> {
        // SAFETY: slot 6.
        Self::call(section, key, |s, k, e| unsafe {
            (self.t().GetInt32)(s, k, e)
        })
    }

    pub fn get_f32(&self, section: &str, key: &str) -> Option<f32> {
        // SAFETY: slot 7.
        Self::call(section, key, |s, k, e| unsafe {
            (self.t().GetFloat)(s, k, e)
        })
    }

    pub fn set_bool(&self, section: &str, key: &str, v: bool) -> bool {
        // SAFETY: slot 1.
        Self::call(section, key, |s, k, e| unsafe {
            (self.t().SetBool)(s, k, v, e)
        })
        .is_some()
    }

    pub fn set_i32(&self, section: &str, key: &str, v: i32) -> bool {
        // SAFETY: slot 2.
        Self::call(section, key, |s, k, e| unsafe {
            (self.t().SetInt32)(s, k, v, e)
        })
        .is_some()
    }

    pub fn set_f32(&self, section: &str, key: &str, v: f32) -> bool {
        // SAFETY: slot 3.
        Self::call(section, key, |s, k, e| unsafe {
            (self.t().SetFloat)(s, k, v, e)
        })
        .is_some()
    }

    /// Drop the user's value so the default applies again.
    pub fn remove_key(&self, section: &str, key: &str) -> bool {
        // SAFETY: slot 10.
        Self::call(section, key, |s, k, e| unsafe {
            (self.t().RemoveKeyInSection)(s, k, e)
        })
        .is_some()
    }

    /// Drop a whole section (our own, `rsvr_apps`).
    pub fn remove_section(&self, section: &str) -> bool {
        let Ok(s) = CString::new(section) else {
            return false;
        };
        let mut err = sys::EVRSettingsError_None;
        // SAFETY: slot 9; the string outlives the call.
        unsafe { (self.t().RemoveSection)(s.as_ptr(), &mut err) };
        err == sys::EVRSettingsError_None
    }
}
