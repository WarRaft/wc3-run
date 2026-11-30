//! imm32: the input method editor, off.

use super::*;

pub fn get(name: &str) -> Imp {
    match name {
        "ImmAssociateContext" => stdcall(2, |_| 0),
        "ImmAssociateContextEx" => stdcall(3, |_| 1),
        "ImmGetContext" => stdcall(1, |_| 0),
        "ImmReleaseContext" => stdcall(2, |_| 1),
        _ => None,
    }
}
