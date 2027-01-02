//! UjAPI's natives of text files, for a map written for it to build and run:
//! they do nothing. A map writes nothing to the disk nor reads it: no file is
//! there, none is made.

use super::features::Native;
use super::frames::give_string;
use crate::cpu::Call;

/// Null, 0, no.
fn none(_: &mut Call) -> u64 {
    0
}

fn no_text(c: &mut Call) -> u64 {
    give_string(c.cpu, "")
}

pub const NATIVES: &[Native] = &[
    Native { name: "TextFileOpen", signature: "(S)Htextfilehandle;", handler: none },
    Native { name: "TextFileExists", signature: "(S)B", handler: none },
    Native { name: "TextFileGetSizeByPath", signature: "(S)I", handler: none },
    Native { name: "TextFileGetSize", signature: "(Htextfilehandle;)I", handler: none },
    Native { name: "TextFileGetPath", signature: "(Htextfilehandle;)S", handler: no_text },
    Native { name: "TextFileClose", signature: "(Htextfilehandle;)V", handler: none },
    Native { name: "TextFileClear", signature: "(Htextfilehandle;)V", handler: none },
    Native { name: "TextFileDelete", signature: "(Htextfilehandle;)V", handler: none },
    Native { name: "TextFileCountLines", signature: "(Htextfilehandle;)I", handler: none },
    Native { name: "TextFileReadLine", signature: "(Htextfilehandle;I)S", handler: no_text },
    Native { name: "TextFileReadAllLines", signature: "(Htextfilehandle;)S", handler: no_text },
    Native { name: "TextFileRead", signature: "(Htextfilehandle;)S", handler: no_text },
    Native { name: "TextFileWriteLine", signature: "(Htextfilehandle;S)V", handler: none },
    Native { name: "SaveTextFileHandle", signature: "(Hhashtable;IIHtextfilehandle;)B", handler: none },
    Native { name: "LoadTextFileHandle", signature: "(Hhashtable;II)Htextfilehandle;", handler: none },
];
