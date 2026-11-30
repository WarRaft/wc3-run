# Matching Game.dll's functions byte for byte

Game.dll 1.26a was built by Visual C++ 2005 (its Rich header: cl.exe and
link.exe 8.0.50727; 450 C++ objects, 53 C) with link-time code generation
(`/GL`, `/LTCG`: its functions' conventions are its own where the linker
saw every caller). A function written again in C++ and compiled by the same
compiler with the same options, its bytes the same as the original's
(relocations aside), is the original, hidden jumps and all; the Rust
replacement is then checked against that, on the host.

- The compiler: [widberg/msvc8.0](https://github.com/widberg/msvc8.0)
  (Visual Studio 2005 Professional's VC, portable; cl.exe 14.00.50727.42),
  cloned at `$MSVC8` (default `../tools/msvc8.0` beside this repository),
  run under Wine (`Wine Devel.app`; its real `wine` binary, Mono and Gecko
  off): `cl.sh`, `link.sh`.
- `src/<name>.cpp`: a function written again; `src/stub.cpp`: what they
  need to link (their data, their addresses taken so `/LTCG` keeps their
  conventions).
- `compare.py`: one function of an `.obj` (`/Gy`) against Game.dll;
  `compare_dll.py`: one linked into a test DLL (`/LTCG`).

```
cd matching/src
../cl.sh /c /O2 /GL /GS- random.cpp stub.cpp
../link.sh /DLL /LTCG /NOENTRY /NODEFAULTLIB /MAP:m.map /OUT:m.dll random.obj stub.obj
python3 ../compare_dll.py <game.dll> m.dll m.map '?Next@CRandom@@QAEIXZ' 6f011390 -v
```

Status: the toolchain runs; `Random_Next` compiles to the same shape
(shifts, corrections, rotations) but not yet the same bytes: the options
and the source's form are still being found.
