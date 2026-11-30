//! gdi32: what the game asks of the screen; it draws with Direct3D.

use super::*;

pub fn get(name: &str) -> Imp {
    match name {
        "GetStockObject" => stdcall(1, |c| 0x4000 + c.arg(0) as u64),
        "FillRgn" => stdcall(3, |_| 1),
        "CreateRectRgn" => stdcall(4, |_| 0x4100),
        "DeleteObject" => stdcall(1, |_| 1),
        "SelectObject" => stdcall(2, |_| 0x4000),
        "GetDeviceCaps" => stdcall(2, |c| match c.arg(1) {
            8 => user32::SCREEN.0 as u64,
            10 => user32::SCREEN.1 as u64,
            12 => 32,
            14 => 1,
            116 => 60,
            _ => 0,
        }),
        _ => None,
    }
}
