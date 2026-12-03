use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;

#[derive(Debug)]
pub struct Image {
    pub base: u64,
    pub entry: u32,
    pub size: u32,
    pub sections: u16,
    pub imports: Directory,
    pub relocations: Directory,
    pub tls: Directory,
    headers_size: u32,
    layout: Vec<Section>,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Directory {
    pub rva: u32,
    pub size: u32,
}

impl Directory {
    pub fn bounds(self, image: &[u8]) -> io::Result<std::ops::Range<usize>> {
        let start = self.rva as usize;
        let end = start.checked_add(self.size as usize);
        match end {
            Some(end) if start != 0 && start < end && end <= image.len() => Ok(start..end),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "directorio PE fuera de la imagen",
            )),
        }
    }

    pub fn is_absent(self) -> bool {
        self.rva == 0 && self.size == 0
    }
}

#[derive(Debug)]
struct Section {
    rva: u32,
    size: u32,
    raw_offset: u32,
    raw_size: u32,
}

pub fn inspect(path: &Path) -> io::Result<Image> {
    let file = File::open(path)?;
    let size = file.metadata()?.len();
    read_image(file, size)
}

pub fn stage(path: &Path) -> io::Result<(Image, Vec<u8>)> {
    let mut file = File::open(path)?;
    let file_size = file.metadata()?.len();
    let image = read_image(&mut file, file_size)?;
    let bytes = stage_image(&mut file, &image)?;
    Ok((image, bytes))
}

fn stage_image(mut input: impl Read + Seek, image: &Image) -> io::Result<Vec<u8>> {
    const MAX_STAGED_IMAGE: u32 = 512 * 1024 * 1024;
    if image.size > MAX_STAGED_IMAGE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "la imagen supera el límite de preparación de 512 MiB",
        ));
    }
    let size = image.size as usize;
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(size).map_err(io::Error::other)?;
    bytes.resize(size, 0);
    input.seek(SeekFrom::Start(0))?;
    input.read_exact(&mut bytes[..image.headers_size as usize])?;

    for section in &image.layout {
        if section.raw_size == 0 {
            continue;
        }
        let start = section.rva as usize;
        input.seek(SeekFrom::Start(section.raw_offset.into()))?;
        input.read_exact(&mut bytes[start..start + section.raw_size as usize])?;
    }
    Ok(bytes)
}

fn read_image(mut input: impl Read + Seek, file_size: u64) -> io::Result<Image> {
    let invalid = || io::Error::new(io::ErrorKind::InvalidData, "imagen PE32+ x64 inválida");
    let mut dos = [0; 64];
    input.read_exact(&mut dos)?;
    if &dos[..2] != b"MZ" {
        return Err(invalid());
    }
    let pe_offset = u64::from(u32_at(&dos, 60));
    input.seek(SeekFrom::Start(pe_offset))?;
    let mut coff = [0; 24];
    input.read_exact(&mut coff)?;
    let sections = u16_at(&coff, 6);
    let optional_size = u64::from(u16_at(&coff, 20));
    if &coff[..4] != b"PE\0\0" || u16_at(&coff, 4) != 0x8664 || sections == 0 || optional_size < 112
    {
        return Err(invalid());
    }

    let mut optional = [0; 112];
    input.read_exact(&mut optional)?;
    let entry = u32_at(&optional, 16);
    let base = u64::from_le_bytes(optional[24..32].try_into().unwrap());
    let size = u32_at(&optional, 56);
    let headers_size = u32_at(&optional, 60);
    let section_table = pe_offset + 24 + optional_size;
    let section_end = section_table + 40 * u64::from(sections);
    if u16_at(&optional, 0) != 0x20b
        || entry >= size
        || section_end > u64::from(headers_size)
        || u64::from(headers_size) > u64::from(size).min(file_size)
    {
        return Err(invalid());
    }

    let count = u64::from(u32_at(&optional, 108));
    if count > (optional_size - 112) / 8 {
        return Err(invalid());
    }
    let mut directory = |index| -> io::Result<Directory> {
        if index >= count {
            return Ok(Directory::default());
        }
        input.seek(SeekFrom::Start(pe_offset + 24 + 112 + 8 * index))?;
        let mut bytes = [0; 8];
        input.read_exact(&mut bytes)?;
        Ok(Directory {
            rva: u32_at(&bytes, 0),
            size: u32_at(&bytes, 4),
        })
    };
    let imports = directory(1)?;
    let relocations = directory(5)?;
    let tls = directory(9)?;

    input.seek(SeekFrom::Start(section_table))?;
    let mut layout = Vec::with_capacity(usize::from(sections));
    for _ in 0..sections {
        let mut section = [0; 40];
        input.read_exact(&mut section)?;
        let raw_size = u32_at(&section, 16);
        let mapped = Section {
            rva: u32_at(&section, 12),
            size: u32_at(&section, 8).max(raw_size),
            raw_offset: u32_at(&section, 20),
            raw_size,
        };
        if mapped
            .rva
            .checked_add(mapped.size)
            .is_none_or(|end| end > size)
            || (raw_size != 0 && u64::from(mapped.raw_offset) + u64::from(raw_size) > file_size)
        {
            return Err(invalid());
        }
        if mapped.size != 0 {
            layout.push(mapped);
        }
    }
    layout.sort_unstable_by_key(|section| section.rva);
    let mut previous_end = headers_size;
    for section in &layout {
        if section.rva < previous_end {
            return Err(invalid());
        }
        previous_end = section.rva + section.size;
    }
    Ok(Image {
        base,
        entry,
        size,
        sections,
        imports,
        relocations,
        tls,
        headers_size,
        layout,
    })
}

fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(bytes[at..at + 2].try_into().unwrap())
}

fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture() -> [u8; 512] {
        let mut bytes = [0; 512];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[60] = 64;
        bytes[64..68].copy_from_slice(b"PE\0\0");
        bytes[68..70].copy_from_slice(&0x8664u16.to_le_bytes());
        bytes[70] = 1;
        bytes[84] = 112;
        bytes[88..90].copy_from_slice(&0x20bu16.to_le_bytes());
        bytes[104..108].copy_from_slice(&0x1000u32.to_le_bytes());
        bytes[144..148].copy_from_slice(&0x2000u32.to_le_bytes());
        bytes[148..152].copy_from_slice(&256u32.to_le_bytes());
        bytes[208..212].copy_from_slice(&256u32.to_le_bytes());
        bytes[212..216].copy_from_slice(&0x1000u32.to_le_bytes());
        bytes[216..220].copy_from_slice(&256u32.to_le_bytes());
        bytes[220..224].copy_from_slice(&256u32.to_le_bytes());
        bytes
    }

    #[test]
    fn reads_layout_and_rejects_wrong_architecture() {
        let mut bytes = fixture();
        let image = read_image(io::Cursor::new(bytes), 512).unwrap();
        assert_eq!(
            (image.entry, image.size, image.sections),
            (0x1000, 0x2000, 1)
        );
        bytes[69] = 0;
        assert!(read_image(io::Cursor::new(bytes), 512).is_err());
    }

    #[test]
    fn prepares_headers_and_sections_and_zero_fills_virtual_tail() {
        let mut bytes = fixture();
        bytes[208..212].copy_from_slice(&512u32.to_le_bytes());
        bytes[256..].fill(0x5a);
        let image = read_image(io::Cursor::new(bytes), 512).unwrap();
        let staged = stage_image(io::Cursor::new(bytes), &image).unwrap();
        assert_eq!(&staged[..256], &bytes[..256]);
        assert!(staged[0x1000..0x1100].iter().all(|&byte| byte == 0x5a));
        assert!(staged[0x1100..0x1200].iter().all(|&byte| byte == 0));
    }

    #[test]
    fn rejects_a_section_outside_the_file_or_mapped_image() {
        let mut bytes = fixture();
        assert!(read_image(io::Cursor::new(bytes), 511).is_err());
        bytes[212..216].copy_from_slice(&0x1f01u32.to_le_bytes());
        assert!(read_image(io::Cursor::new(bytes), 512).is_err());
    }
}
