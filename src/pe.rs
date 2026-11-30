//! PE images (32-bit): the headers a loader needs. The rest (imports,
//! exports, relocations) is read from the image once mapped, by RVA.

pub struct Pe {
    pub image_base: u32,
    pub entry: u32,
    pub image_size: u32,
    pub headers_size: u32,
    pub dll: bool,
    pub sections: Vec<Section>,
    /// The data directories: (RVA, size).
    pub dirs: Vec<(u32, u32)>,
}

pub struct Section {
    pub name: String,
    pub va: u32,
    pub virtual_size: u32,
    pub raw: u32,
    pub raw_size: u32,
    pub characteristics: u32,
}

pub const DIR_EXPORT: usize = 0;
pub const DIR_IMPORT: usize = 1;
pub const DIR_RELOC: usize = 5;
pub const DIR_TLS: usize = 9;

fn u16_at(b: &[u8], at: usize) -> Result<u16, String> {
    b.get(at..at + 2).map(|s| u16::from_le_bytes([s[0], s[1]])).ok_or_else(|| format!("truncated at {at:#x}"))
}

fn u32_at(b: &[u8], at: usize) -> Result<u32, String> {
    b.get(at..at + 4).map(|s| u32::from_le_bytes([s[0], s[1], s[2], s[3]])).ok_or_else(|| format!("truncated at {at:#x}"))
}

pub fn parse(b: &[u8]) -> Result<Pe, String> {
    if b.get(..2) != Some(b"MZ") {
        return Err("not an MZ file".into());
    }
    let pe = u32_at(b, 0x3C)? as usize;
    if b.get(pe..pe + 4) != Some(b"PE\0\0") {
        return Err("no PE header".into());
    }
    let coff = pe + 4;
    if u16_at(b, coff)? != 0x14C {
        return Err("not i386".into());
    }
    let sections = u16_at(b, coff + 2)? as usize;
    let opt_size = u16_at(b, coff + 16)? as usize;
    let characteristics = u16_at(b, coff + 18)?;
    let opt = coff + 20;
    if u16_at(b, opt)? != 0x10B {
        return Err("not PE32".into());
    }
    let ndirs = (u32_at(b, opt + 92)? as usize).min(16);
    let dirs = (0..ndirs).map(|i| Ok((u32_at(b, opt + 96 + 8 * i)?, u32_at(b, opt + 100 + 8 * i)?))).collect::<Result<_, String>>()?;
    let sec = opt + opt_size;
    let sections = (0..sections)
        .map(|i| {
            let s = sec + 40 * i;
            let name = b.get(s..s + 8).ok_or("truncated section table")?;
            Ok(Section {
                name: String::from_utf8_lossy(name).trim_end_matches('\0').to_string(),
                virtual_size: u32_at(b, s + 8)?,
                va: u32_at(b, s + 12)?,
                raw_size: u32_at(b, s + 16)?,
                raw: u32_at(b, s + 20)?,
                characteristics: u32_at(b, s + 36)?,
            })
        })
        .collect::<Result<_, String>>()?;
    Ok(Pe {
        entry: u32_at(b, opt + 16)?,
        image_base: u32_at(b, opt + 28)?,
        image_size: u32_at(b, opt + 56)?,
        headers_size: u32_at(b, opt + 60)?,
        dll: characteristics & 0x2000 != 0,
        sections,
        dirs,
    })
}
