use std::{
    ffi::OsStr,
    os::windows::ffi::OsStrExt,
    ptr,
    time::Duration,
};

use anyhow::{anyhow, Result};
use windows_sys::Win32::{
    Foundation::{CloseHandle, GetLastError, HANDLE, WAIT_OBJECT_0, WAIT_TIMEOUT},
    Security::SECURITY_ATTRIBUTES,
    System::Threading::{CreateEventW, SetEvent, WaitForSingleObject},
};

pub const APP_TRAY_READY_EVENT_NAME: &str = "Local\\git-proxy-sync-tray-ready";

pub struct NamedEvent {
    handle: HANDLE,
}

impl NamedEvent {
    pub fn create(name: &str) -> Result<Self> {
        let wide_name = to_wide(name);
        let handle = unsafe {
            CreateEventW(
                ptr::null::<SECURITY_ATTRIBUTES>(),
                1,
                0,
                wide_name.as_ptr(),
            )
        };

        if handle.is_null() {
            return Err(anyhow!("CreateEventW failed with error code {}", unsafe {
                GetLastError()
            }));
        }

        Ok(Self { handle })
    }

    pub fn signal(&self) -> Result<()> {
        if unsafe { SetEvent(self.handle) } == 0 {
            return Err(anyhow!("SetEvent failed with error code {}", unsafe {
                GetLastError()
            }));
        }

        Ok(())
    }

    pub fn wait(&self, timeout: Duration) -> Result<bool> {
        let timeout_ms = timeout.as_millis().min(u32::MAX as u128) as u32;

        match unsafe { WaitForSingleObject(self.handle, timeout_ms) } {
            WAIT_OBJECT_0 => Ok(true),
            WAIT_TIMEOUT => Ok(false),
            status => Err(anyhow!(
                "WaitForSingleObject failed with status {status} and error code {}",
                unsafe { GetLastError() }
            )),
        }
    }
}

impl Drop for NamedEvent {
    fn drop(&mut self) {
        if !self.handle.is_null() {
            unsafe {
                CloseHandle(self.handle);
            }
        }
    }
}

fn to_wide(value: &str) -> Vec<u16> {
    OsStr::new(value)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::NamedEvent;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};

    #[test]
    fn named_event_signals_readiness() {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("system clock should be after unix epoch")
            .as_nanos();
        let event = NamedEvent::create(&format!("Local\\git-proxy-sync-test-{timestamp}"))
            .expect("named event should be created");

        assert!(!event
            .wait(Duration::from_millis(0))
            .expect("initial wait should succeed"));

        event.signal().expect("signal should succeed");

        assert!(event
            .wait(Duration::from_millis(0))
            .expect("signaled wait should succeed"));
    }
}
