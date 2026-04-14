use std::{
    ffi::OsStr,
    os::windows::ffi::OsStrExt,
    ptr,
};

use anyhow::{anyhow, Result};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE},
    Security::SECURITY_ATTRIBUTES,
    System::Threading::CreateMutexW,
};

pub const APP_INSTANCE_NAME: &str = "Local\\git-proxy-sync-single-instance";

/// Process-wide single instance guard implemented with a named Windows mutex.
pub struct SingleInstance {
    handle: HANDLE,
}

impl SingleInstance {
    /// Attempts to acquire a named mutex.
    ///
    /// Returns `Ok(None)` when another process already owns the mutex.
    pub fn acquire(name: &str) -> Result<Option<Self>> {
        let wide_name = to_wide(name);
        let handle = unsafe {
            CreateMutexW(
                ptr::null::<SECURITY_ATTRIBUTES>(),
                0,
                wide_name.as_ptr(),
            )
        };

        if handle.is_null() {
            return Err(anyhow!("CreateMutexW failed with error code {}", unsafe {
                GetLastError()
            }));
        }

        let last_error = unsafe { GetLastError() };
        if last_error == ERROR_ALREADY_EXISTS {
            unsafe {
                CloseHandle(handle);
            }
            return Ok(None);
        }

        Ok(Some(Self { handle }))
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                CloseHandle(self.handle);
            }
        }
    }
}

pub fn is_running(name: &str) -> Result<bool> {
    Ok(SingleInstance::acquire(name)?.is_none())
}

fn to_wide(value: &str) -> Vec<u16> {
    OsStr::new(value)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}
