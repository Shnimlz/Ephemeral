use crate::image::Directory;
use std::io;

#[derive(Debug, PartialEq, Eq)]
pub enum Symbol<'a> {
    Name(&'a str),
    Ordinal(u16),
}

#[derive(Debug)]
pub struct Import<'a> {
    pub slot: u32,
    pub symbol: Symbol<'a>,
}

#[derive(Debug)]
pub struct Module<'a> {
    pub name: &'a str,
    pub imports: Vec<Import<'a>>,
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "tabla de imports PE inválida")
}

pub fn read(image: &[u8], directory: Directory) -> io::Result<Vec<Module<'_>>> {
    if directory.is_absent() {
        return Ok(Vec::new());
    }
    let mut modules = Vec::new();
    for descriptor in image[directory.bounds(image)?].as_chunks::<20>().0 {
        if descriptor.iter().all(|&byte| byte == 0) {
            return Ok(modules);
        }
        let field = |offset| u32::from_le_bytes(descriptor[offset..offset + 4].try_into().unwrap());
        let lookup = field(0);
        let name = name_at(image, field(12))?;
        let iat = field(16);
        if iat == 0 {
            return Err(invalid());
        }
        let mut source = if lookup == 0 { iat } else { lookup };
        let mut slot = iat;
        let mut imports = Vec::new();
        loop {
            let value = thunk(image, source)?;
            thunk(image, slot)?;
            if value == 0 {
                break;
            }
            let symbol = if value & (1 << 63) != 0 {
                if value & 0x7fff_ffff_ffff_0000 != 0 {
                    return Err(invalid());
                }
                Symbol::Ordinal(value as u16)
            } else {
                let hint = u32::try_from(value).map_err(|_| invalid())?;
                Symbol::Name(name_at(image, hint.checked_add(2).ok_or_else(invalid)?)?)
            };
            imports.push(Import { symbol, slot });
            source = source.checked_add(8).ok_or_else(invalid)?;
            slot = slot.checked_add(8).ok_or_else(invalid)?;
        }
        modules.push(Module { name, imports });
    }
    Err(invalid())
}

fn thunk(image: &[u8], rva: u32) -> io::Result<u64> {
    let start = rva as usize;
    let end = start.checked_add(8).ok_or_else(invalid)?;
    let bytes = image.get(start..end).ok_or_else(invalid)?;
    Ok(u64::from_le_bytes(bytes.try_into().unwrap()))
}

fn name_at(image: &[u8], rva: u32) -> io::Result<&str> {
    if rva == 0 {
        return Err(invalid());
    }
    let bytes = image.get(rva as usize..).ok_or_else(invalid)?;
    let end = bytes
        .iter()
        .position(|&byte| byte == 0)
        .ok_or_else(invalid)?;
    let name = &bytes[..end];
    if name.is_empty() || !name.is_ascii() {
        return Err(invalid());
    }
    Ok(std::str::from_utf8(name).unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_names_ordinals_and_iat_slots() {
        let mut image = [0; 256];
        image[32] = 96;
        image[44] = 80;
        image[48] = 128;
        image[80..88].copy_from_slice(b"test.dll");
        image[96] = 160;
        image[104..112].copy_from_slice(&((1u64 << 63) | 7).to_le_bytes());
        image[162..166].copy_from_slice(b"Func");
        let directory = Directory { rva: 32, size: 40 };
        let modules = read(&image, directory).unwrap();
        assert_eq!(modules[0].name, "test.dll");
        assert_eq!(modules[0].imports[0].symbol, Symbol::Name("Func"));
        assert_eq!(modules[0].imports[0].slot, 128);
        assert_eq!(modules[0].imports[1].symbol, Symbol::Ordinal(7));
        image[48] = 248;
        assert!(read(&image, directory).is_err());
    }
}
