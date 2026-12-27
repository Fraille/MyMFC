//! Read the Windows EMI v2 CPU package counter only. Unsupported meters are optional.
use std::{fs::File, os::windows::io::AsRawHandle, time::Instant};
use windows_sys::Win32::System::{IO::DeviceIoControl, Registry::*};
fn read(f: &File, op: u32) -> Option<Vec<u8>> {
    let mut buf = vec![0u8; 8192];
    let mut n = 0;
    // Buffered, read-only IOCTL_EMI_GET_VERSION / METADATA / MEASUREMENT (emi.h).
    let ok = unsafe {
        DeviceIoControl(
            f.as_raw_handle(),
            0x224000 + 4 * op,
            std::ptr::null(),
            0,
            buf.as_mut_ptr().cast(),
            buf.len() as u32,
            &mut n,
            std::ptr::null_mut(),
        )
    };
    if ok == 0 {
        return None;
    }
    buf.truncate(n as usize);
    Some(buf)
}
fn channel(bytes: &[u8]) -> Option<usize> {
    let count = u16::from_le_bytes(bytes.get(66..68)?.try_into().ok()?);
    let mut offset = 68;
    let mut result = None;
    for i in 0..usize::from(count) {
        let unit = u32::from_le_bytes(bytes.get(offset..offset + 4)?.try_into().ok()?);
        let len = u16::from_le_bytes(bytes.get(offset + 4..offset + 6)?.try_into().ok()?) as usize;
        let name = String::from_utf16_lossy(
            &bytes
                .get(offset + 6..offset + 6 + len)?
                .as_chunks::<2>()
                .0
                .iter()
                .map(|c| u16::from_le_bytes([c[0], c[1]]))
                .take_while(|v| *v != 0)
                .collect::<Vec<_>>(),
        );
        if name.starts_with("RAPL_Package") && name.ends_with("_PKG") {
            if result.is_some() || unit != 0 {
                return None;
            }
            result = Some(i)
        }
        offset += 6 + len;
    }
    result
}
fn open() -> Option<(File, usize)> {
    let path: Vec<_> =
        r"SYSTEM\CurrentControlSet\Control\DeviceClasses\{45BD8344-7ED6-49cf-A440-C276C933B053}"
            .encode_utf16()
            .chain([0])
            .collect();
    let mut key = std::ptr::null_mut();
    if unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, path.as_ptr(), 0, KEY_READ, &mut key) } != 0 {
        return None;
    }
    let mut paths = Vec::new();
    for i in 0..32 {
        let mut name = [0u16; 512];
        if unsafe { RegEnumKeyW(key, i, name.as_mut_ptr(), 512) } != 0 {
            break;
        }
        let name =
            String::from_utf16_lossy(&name[..name.iter().position(|x| *x == 0).unwrap_or(512)]);
        if let Some(n) = name.strip_prefix("##?#ACPI#GenuineIntel") {
            paths.push(format!(r"\\?\ACPI#GenuineIntel{n}"))
        }
    }
    unsafe { RegCloseKey(key) };
    paths.into_iter().find_map(|p| {
        let f = File::open(p).ok()?;
        if read(&f, 0)? != [2, 0] {
            return None;
        }
        let ch = channel(&read(&f, 2)?)?;
        Some((f, ch))
    })
}
fn watts(old: u64, new: u64, seconds: f64) -> Option<f64> {
    let w = new.checked_sub(old)? as f64 * 3.6e-9 / seconds;
    (seconds > 0.0 && seconds <= 15.0 && w > 0.0 && w < 2000.0).then_some(w)
}
pub struct Meter {
    source: Option<(File, usize)>,
    last: Option<(u64, Instant)>,
}
impl Meter {
    pub fn new() -> Self {
        Self {
            source: open(),
            last: None,
        }
    }
    pub fn sample(&mut self) -> Option<(f64, f64)> {
        let (f, i) = self.source.as_ref()?;
        let previous = self.last.take();
        let value = u64::from_le_bytes(read(f, 3)?.get(i * 16..i * 16 + 8)?.try_into().ok()?);
        let now = Instant::now();
        self.last = Some((value, now));
        let (old, start) = previous?;
        let seconds = now.duration_since(start).as_secs_f64();
        Some((watts(old, value, seconds)?, seconds))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn package_meter() {
        let mut bytes = vec![0; 68];
        bytes[66] = 2;
        for name in ["RAPL_Package0_PP0", "RAPL_Package0_PKG"] {
            bytes.extend([0, 0, 0, 0, 100, 0]);
            let mut words = [0u16; 50];
            for (w, v) in words.iter_mut().zip(name.encode_utf16()) {
                *w = v
            }
            for word in words {
                bytes.extend(word.to_le_bytes())
            }
        }
        assert_eq!(channel(&bytes), Some(1));
        assert_eq!(channel(&bytes[..100]), None);
        assert_eq!(watts(0, 50_000_000_000, 6.0), Some(30.0));
        assert!(watts(50, 10, 5.0).is_none());
        assert!(watts(0, 123, 20.0).is_none());
    }
}
