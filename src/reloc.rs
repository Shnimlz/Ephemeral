use crate::image::Directory;
use std::io;

fn invalid() -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        "tabla de reubicaciones PE inválida",
    )
}

pub fn apply(
    image: &mut [u8],
    directory: Directory,
    old_base: u64,
    new_base: u64,
) -> io::Result<usize> {
    if old_base == new_base {
        return Ok(0);
    }
    let delta = new_base.wrapping_sub(old_base);
    let mut range = directory.bounds(image)?;
    let mut slots = Vec::new();
    while !range.is_empty() {
        let bytes = &image[range.clone()];
        if bytes.len() < 8 {
            return Err(invalid());
        }
        let page = u32::from_le_bytes(bytes[..4].try_into().unwrap());
        let size = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
        if size < 8 || !size.is_multiple_of(2) || size > bytes.len() {
            return Err(invalid());
        }
        for entry in bytes[8..size].as_chunks::<2>().0 {
            let entry = u16::from_le_bytes(*entry);
            match entry >> 12 {
                0 => {}
                10 => {
                    let start = page
                        .checked_add(u32::from(entry & 0xfff))
                        .ok_or_else(invalid)? as usize;
                    if start.checked_add(8).is_none_or(|end| end > image.len()) {
                        return Err(invalid());
                    }
                    slots.push(start);
                }
                _ => return Err(invalid()),
            }
        }
        range.start += size;
    }
    slots.sort_unstable();
    if slots.windows(2).any(|pair| pair[1] - pair[0] < 8) {
        return Err(invalid());
    }
    for &offset in &slots {
        let bytes = &mut image[offset..offset + 8];
        let value = u64::from_le_bytes(bytes.try_into().unwrap());
        bytes.copy_from_slice(&value.wrapping_add(delta).to_le_bytes());
    }
    Ok(slots.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adjusts_dir64_and_validates_before_writing() {
        let mut image = [0; 64];
        image[20] = 12;
        image[24..26].copy_from_slice(&0xa008u16.to_le_bytes());
        image[26..28].copy_from_slice(&0xa03fu16.to_le_bytes());
        image[8..16].copy_from_slice(&0x1020u64.to_le_bytes());
        let table = Directory { rva: 16, size: 12 };
        let before = image;
        assert!(apply(&mut image, table, 0x1000, 0x2000).is_err());
        assert_eq!(image, before);
        image[26..28].fill(0);
        assert_eq!(apply(&mut image, table, 0x1000, 0x2000).unwrap(), 1);
        assert_eq!(u64::from_le_bytes(image[8..16].try_into().unwrap()), 0x2020);
    }
}
