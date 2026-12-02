//! Sound files of any kind our Miles decodes (`win/mss32.rs`), not only
//! the game's `.wav` and `.mp3`: a map's sounds and music as `.ogg` or
//! `.flac`, and WAVs the game's Miles couldn't take (24 or 32 bits, float,
//! WAVE_FORMAT_EXTENSIBLE; any rate, stereo for 3D sounds too).
//!
//! A sound's kind comes from its name (Game.dll +0x6ce350, on the sound,
//! ECX: its name at +0x34, the kind it sets at +0x16c: 1 `.wav`, 2 `.mp3`,
//! 3 `.mid`/`.xmi`; another extension, and the sound isn't made). `.ogg`,
//! `.oga` and `.flac` are made the mp3's kind: the game then takes the file
//! as Miles' compressed one (`AIL_file_type` 13), which `AIL_decompress_ASI`
//! and `AIL_set_named_sample_file` decode by what the file is.
//!
//! A sound's duration (`GetSoundFileDuration`, Game.dll +0x6c7480) of a
//! compressed file starts with its first MPEG frame's header read (+0x6c73e0:
//! ECX the file, ESI the AILSOUNDINFO it fills; 0 when the header's layer
//! bits are 0). Ogg's and FLAC's first bytes pass it by chance, a RIFF's
//! don't: the header is read only from an MPEG file (a frame's sync, or
//! ID3), any other file passes as it is (its length is the sample's, from
//! `AIL_set_named_sample_file`).

use crate::cpu::Cpu;
use crate::{hook, mem};

/// The kind from the name.
const KIND: u32 = 0x6F6C_E350;
/// Its first bytes: push esi; push edi; mov edi, ecx; lea ecx, [edi+34h]; mov dl, '.'.
const KIND_BYTES: [u8; 9] = [0x56, 0x57, 0x8B, 0xF9, 0x8D, 0x4F, 0x34, 0xB2, 0x2E];
/// The MPEG frame header read.
const HEADER: u32 = 0x6F6C_73E0;
/// Its first bytes: mov al, [ecx+1]; add ecx, 1.
const HEADER_BYTES: [u8; 6] = [0x8A, 0x41, 0x01, 0x83, 0xC1, 0x01];
/// The mp3's kind.
const MP3: u32 = 2;

pub fn install(cpu: &mut dyn Cpu) {
    let known = |at: u32, bytes: &[u8]| unsafe { mem::slice(at, bytes.len() as u32) } == bytes;
    if !(known(KIND, &KIND_BYTES) && known(HEADER, &HEADER_BYTES)) {
        log::error!("sounds: Game.dll's sound kinds aren't what's expected");
        return;
    }
    let r = (|| -> std::io::Result<()> {
        let (original, _) = hook::trampoline(KIND)?;
        hook::replace(
            cpu,
            KIND,
            0,
            std::sync::Arc::new(move |c| {
                let name = unsafe { mem::read_cstr(c.ecx + 0x34) };
                let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase());
                if matches!(ext.as_deref(), Some("ogg" | "oga" | "flac")) {
                    unsafe { mem::write_u32(c.ecx + 0x16C, MP3) };
                    return 0;
                }
                hook::call_this(c.cpu, original, c.ecx) as u64
            }),
        )?;
        let (original, _) = hook::trampoline(HEADER)?;
        hook::replace(
            cpu,
            HEADER,
            0,
            std::sync::Arc::new(move |c| {
                let b = unsafe { mem::slice(c.ecx, 3) };
                if b[0] == 0xFF || b == b"ID3" {
                    return hook::call_regs(c.cpu, original, hook::Regs32 { ecx: c.ecx, esi: c.esi, ..Default::default() }, &[]) as u64;
                }
                1
            }),
        )
    })();
    if let Err(e) = r {
        log::error!("sounds: {e}");
    }
}
