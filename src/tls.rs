use crate::image::Directory;
use std::io;
use std::ops::Range;

pub struct TlsPlan {
    pub initial_bytes: Range<usize>,
    pub zero_fill: u32,
    pub index_slot: usize,
    pub callbacks: Vec<usize>,
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "directorio TLS PE inválido")
}

pub fn inspect(image: &[u8], directory: Directory, image_base: u64) -> io::Result<Option<TlsPlan>> {
    if directory.is_absent() {
        return Ok(None);
    }
    let range = directory.bounds(image)?;
    let tls = image[range].get(..40).ok_or_else(invalid)?;
    let va = |offset| u64::from_le_bytes(tls[offset..offset + 8].try_into().unwrap());
    let rva = |address: u64| {
        let offset = address.checked_sub(image_base).ok_or_else(invalid)?;
        usize::try_from(offset)
            .ok()
            .filter(|&offset| offset <= image.len())
            .ok_or_else(invalid)
    };
    let initial_bytes = match (va(0), va(8)) {
        (0, 0) => 0..0,
        (start, end) if start != 0 && end >= start => rva(start)?..rva(end)?,
        _ => return Err(invalid()),
    };
    let index_slot = rva(va(16))?;
    if index_slot
        .checked_add(4)
        .is_none_or(|end| end > image.len())
    {
        return Err(invalid());
    }

    let mut callbacks = Vec::new();
    if va(24) != 0 {
        let start = rva(va(24))?;
        let mut terminated = false;
        for address in image[start..].as_chunks::<8>().0 {
            let address = u64::from_le_bytes(*address);
            if address == 0 {
                terminated = true;
                break;
            }
            let offset = rva(address)?;
            if offset == image.len() {
                return Err(invalid());
            }
            callbacks.push(offset);
        }
        if !terminated {
            return Err(invalid());
        }
    }
    let zero_fill = u32::from_le_bytes(tls[32..36].try_into().unwrap());
    Ok(Some(TlsPlan {
        initial_bytes,
        zero_fill,
        index_slot,
        callbacks,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plans_tls_against_relocated_base() {
        let base = 0x140010000u64;
        let mut bytes = [0; 256];
        for (offset, value) in [(32, 128), (40, 132), (48, 140), (56, 144), (144, 192)] {
            bytes[offset..offset + 8].copy_from_slice(&(base + value).to_le_bytes());
        }
        bytes[64] = 8;
        let dir = Directory { rva: 32, size: 40 };
        let plan = inspect(&bytes, dir, base).unwrap().unwrap();
        assert_eq!(plan.initial_bytes, 128..132);
        assert_eq!(plan.zero_fill, 8);
        assert_eq!(plan.index_slot, 140);
        assert_eq!(plan.callbacks, [192]);
        bytes[48..56].copy_from_slice(&(base + 255).to_le_bytes());
        assert!(inspect(&bytes, dir, base).is_err());
    }
}
