// What the matched functions need to link: their data, and their address
// taken (an exported table) so link-time code generation keeps their
// conventions as the game's many callers have them.
unsigned char RandomTable[0x400];
struct CRandom {
    unsigned int m_value;
    unsigned int m_offsets;
    unsigned int Next();
};
typedef unsigned int (CRandom::*NextFn)();
extern "C" __declspec(dllexport) NextFn Functions[] = {&CRandom::Next};
