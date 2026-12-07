#!/bin/sh
# src/game/stpl_sites.rs made again: every family of src/game/stpl.rs by
# its first function (and the callee its sites must call).
#   WC3RUN_GAME_DLL=<game.dll> tools/stpl-sites.sh
here=$(cd "$(dirname "$0")/.." && pwd)
python3 "$here/tools/twins.py" \
    UNLINK_TWO=6f003ab0 CLEAR=6f003c20:6f003990@3 CLEAR_0=6f003c20:6f007c20@3 UNLINK=6f2d66a0 UNLINK_TWO_IF=6f014bb0 LINK_NODE=6f012fe0 LINK_NODE_0=6f2d39f0 \
    HASH_TABLE_NEW_C=6f0047b0:6f003990@56 HASH_TABLE_NEW_10=6f322920:6f003990@56 LINK_DTOR=6f4d5ce0 \
    RELEASE=6f0101c0 UNLINK_ALL=6f003990 UNLINK_ALL_0=6f007c20 LIST_DELETE=6f003ff0:6f003990@4 LISTS_FREE=6f0043f0:6f003990@23 HASH_MONITOR=6f005210 HASH_INIT=6f0051b0:6f003990@44 \
    HASH_FIND=6f004330 HASH_FIND_KEY=6f264d50 HASH_FIND_KEY4=6f001ec0 FILL8=6f378720 FILL4=6f468490 \
    POW2_8=6f0107b0 POW2_8_NW=6f255dd0 POW2_12=6f02c590 POW2_16=6f3a0420 POW2_21=6f003200 POW2_32=6f0e0ea0 POW2_64=6f00a6e0 POW2_10=6f4dbe60 POW2_64_NW=6f115ad0 \
    > "$here/src/game/stpl_sites.rs"
