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
            8 => user32::screen().0 as u64,
            10 => user32::screen().1 as u64,
            12 => 32,
            14 => 1,
            116 => 60,
            _ => 0,
        }),
        "ChoosePixelFormat" => stdcall(2, |_| 1),
        "SetPixelFormat" => stdcall(3, |_| 1),
        "DescribePixelFormat" => stdcall(4, |c| {
            if c.arg(3) != 0 && c.arg(2) >= 40 {
                let mut b = [0u8; 40];
                b[0] = 40;
                b[2] = 1;
                b[4] = 0x25; // draw to window, OpenGL, double buffered
                b[9] = 32;
                (b[10], b[11], b[12], b[13], b[14], b[15], b[16], b[17]) = (8, 16, 8, 8, 8, 0, 8, 24);
                b[23] = 24;
                b[24] = 8;
                unsafe { mem::write(c.arg(3), &b) };
            }
            1
        }),
        "SwapBuffers" => stdcall(1, |_| {
            host::gl_swap();
            host::pump_frame();
            1
        }),
        "GetDeviceGammaRamp" => stdcall(2, |c| {
            let b: Vec<u8> = (0..3).flat_map(|_| (0..256u32).flat_map(|i| ((i * 257) as u16).to_le_bytes())).collect();
            unsafe { mem::write(c.arg(1), &b) };
            1
        }),
        "SetDeviceGammaRamp" => stdcall(2, |_| 1),
        "CreateSolidBrush" | "CreatePen" | "CreateFontA" | "CreateRectRgnIndirect" | "CreateDIBitmap" => {
            let n = match name {
                "CreateSolidBrush" | "CreateRectRgnIndirect" => 1,
                "CreatePen" => 3,
                "CreateDIBitmap" => 6,
                _ => 14,
            };
            stdcall(n, |_| 0x4200)
        }
        "SetBkColor" | "SetTextColor" | "SetBkMode" | "SetTextAlign" | "GetBkColor" => stdcall(if name == "GetBkColor" { 1 } else { 2 }, |_| 0),
        "CombineRgn" => stdcall(4, |_| 1),
        "MoveToEx" => stdcall(4, |_| 1),
        "LineTo" => stdcall(3, |_| 1),
        "TextOutW" => stdcall(5, |_| 1),
        "GetTextExtentPoint32A" => stdcall(4, |c| {
            unsafe {
                mem::write_u32(c.arg(3), 8 * c.arg(2));
                mem::write_u32(c.arg(3) + 4, 16);
            }
            1
        }),
        _ => None,
    }
}
