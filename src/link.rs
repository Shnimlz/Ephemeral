#[cfg(any(windows, test))]
use crate::image::Directory;
#[cfg(any(windows, test))]
use crate::imports::{self, Symbol};
#[cfg(any(windows, test))]
use std::collections::BTreeMap;
use std::io;

#[cfg(any(windows, test))]
pub struct LinkReport {
    patches: BTreeMap<u32, u64>,
    pub missing: BTreeMap<String, usize>,
}

#[cfg(any(windows, test))]
impl LinkReport {
    pub fn resolved(&self) -> usize {
        self.patches.len()
    }

    pub fn apply(&self, image: &mut [u8]) -> io::Result<()> {
        if !self.missing.is_empty() {
            return Err(io::Error::other("faltan imports para completar el enlace"));
        }
        if self.patches.last_key_value().is_some_and(|(&slot, _)| {
            (slot as usize)
                .checked_add(8)
                .is_none_or(|end| end > image.len())
        }) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "IAT fuera de la imagen",
            ));
        }
        for (&slot, &address) in &self.patches {
            let slot = slot as usize;
            image[slot..slot + 8].copy_from_slice(&address.to_le_bytes());
        }
        Ok(())
    }
}

#[cfg(any(windows, test))]
pub fn plan(
    image: &[u8],
    directory: Directory,
    mut resolve: impl FnMut(&str, &Symbol<'_>) -> Option<u64>,
) -> io::Result<LinkReport> {
    let mut report = LinkReport {
        patches: BTreeMap::new(),
        missing: BTreeMap::new(),
    };
    for module in imports::read(image, directory)? {
        for item in &module.imports {
            if let Some(address) =
                resolve(module.name, &item.symbol).filter(|&address| address != 0)
            {
                let overlaps_previous = report
                    .patches
                    .range(..=item.slot)
                    .next_back()
                    .is_some_and(|(&slot, _)| item.slot - slot < 8);
                let overlaps_next = report
                    .patches
                    .range(item.slot..)
                    .next()
                    .is_some_and(|(&slot, _)| slot - item.slot < 8);
                if overlaps_previous || overlaps_next {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidData,
                        "entradas IAT solapadas",
                    ));
                }
                report.patches.insert(item.slot, address);
            } else {
                *report
                    .missing
                    .entry(module.name.to_ascii_lowercase())
                    .or_default() += 1;
            }
        }
    }
    Ok(report)
}

#[cfg(windows)]
pub fn check(path: &std::path::Path) -> io::Result<bool> {
    use windows::Win32::Foundation::{FreeLibrary, HMODULE};
    use windows::Win32::System::LibraryLoader::{
        GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExA,
    };
    use windows::core::PCSTR;

    struct Library(HMODULE);

    impl Drop for Library {
        fn drop(&mut self) {
            // SAFETY: the handle owns one successful LoadLibraryExA reference.
            let _ = unsafe { FreeLibrary(self.0) };
        }
    }

    let (image, mut bytes) = crate::image::stage(path)?;
    let mut libraries = BTreeMap::<String, Option<Library>>::new();
    // Name/ordinal dispatch and the System32 search flag are adapted from
    // VIctory-xmem's host.rs at 241c79e303e197dc0184323fbf0cd8dc82a3eb6e.
    let report = plan(&bytes, image.imports, |dll, symbol| {
        let dll = dll.to_ascii_lowercase();
        if !system_name(&dll) {
            return None;
        }
        let module = libraries
            .entry(dll.clone())
            .or_insert_with(|| {
                let name = std::ffi::CString::new(dll).ok()?;
                // SAFETY: the NUL-terminated DLL basename lives through this System32 lookup.
                unsafe {
                    LoadLibraryExA(
                        PCSTR(name.as_ptr().cast()),
                        None,
                        LOAD_LIBRARY_SEARCH_SYSTEM32,
                    )
                }
                .ok()
                .map(Library)
            })
            .as_ref()?;
        let procedure = match symbol {
            Symbol::Name(name) => {
                let name = std::ffi::CString::new(*name).ok()?;
                // SAFETY: the module and the NUL-terminated name live through the call.
                unsafe { GetProcAddress(module.0, PCSTR(name.as_ptr().cast())) }
            }
            Symbol::Ordinal(ordinal) => {
                // SAFETY: the module is live and Win32 accepts a low-word ordinal.
                unsafe { GetProcAddress(module.0, PCSTR(usize::from(*ordinal) as *const u8)) }
            }
        };
        procedure.map(|address| address as usize as u64)
    })?;
    println!("Imports del host resueltos: {}", report.resolved());
    for (name, count) in &report.missing {
        println!("{name}: {count} pendientes");
    }
    if !report.missing.is_empty() {
        return Ok(false);
    }
    report.apply(&mut bytes)?;
    println!("Tabla IAT enlazada en memoria.");
    Ok(true)
}

#[cfg(not(windows))]
pub fn check(_path: &std::path::Path) -> io::Result<bool> {
    Err(io::Error::new(
        io::ErrorKind::Unsupported,
        "la resolución de DLL requiere Ephemeral.exe en Windows",
    ))
}

#[cfg(any(windows, test))]
fn system_name(name: &str) -> bool {
    if !name
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b"-_.".contains(&byte))
        || !name.ends_with(".dll")
    {
        return false;
    }
    name.starts_with("api-ms-win-")
        || name.starts_with("ext-ms-win-")
        || matches!(
            name,
            "kernel32.dll"
                | "kernelbase.dll"
                | "ntdll.dll"
                | "advapi32.dll"
                | "bcrypt.dll"
                | "msvcp140.dll"
                | "vcruntime140.dll"
                | "vcruntime140_1.dll"
                | "mfplat.dll"
                | "mfreadwrite.dll"
                | "winhttp.dll"
                | "ws2_32.dll"
                | "user32.dll"
                | "ucrtbase.dll"
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_allowed_basename_can_load() {
        assert!(system_name("api-ms-win-core-file-l1-1-0.dll"));
        assert!(!system_name("d3d12_xs.dll"));
        assert!(!system_name("api-ms-win-core-../local.dll"));
    }

    #[test]
    fn writes_a_complete_iat_and_leaves_incomplete_images_untouched() {
        let mut bytes = [0; 256];
        bytes[32] = 96;
        bytes[44] = 72;
        bytes[48] = 128;
        bytes[72..84].copy_from_slice(b"kernel32.dll");
        bytes[96] = 160;
        bytes[162..166].copy_from_slice(b"Name");
        let dir = Directory { rva: 32, size: 40 };
        let original = bytes;
        let missing = plan(&bytes, dir, |_, _| None).unwrap();
        assert!(missing.apply(&mut bytes).is_err());
        assert_eq!(bytes, original);
        let complete = plan(&bytes, dir, |dll, symbol| {
            assert_eq!(dll, "kernel32.dll");
            assert_eq!(*symbol, Symbol::Name("Name"));
            Some(0x12345678)
        })
        .unwrap();
        assert_eq!(complete.resolved(), 1);
        complete.apply(&mut bytes).unwrap();
        assert_eq!(&bytes[128..136], &0x12345678u64.to_le_bytes());
    }
}
