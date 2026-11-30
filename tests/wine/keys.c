/* keys.exe <delay ms> <key>...: Warcraft III's window found, each key
   (a letter or a VK in hex, 0x..) sent to it as a press and a release, the
   delay before each: the game driven under Wine as wc3-run's scripts
   drive it (tests/maps/saveload.sh's reference). Built with matching/cl.sh. */
#include <windows.h>
#include <stdlib.h>

int main(int argc, char **argv) {
    int delay = argc > 1 ? atoi(argv[1]) : 5000;
    HWND w = 0;
    int i, tries;
    for (tries = 0; tries < 600 && !w; tries++) {
        w = FindWindowA("Warcraft III", NULL);
        if (!w) Sleep(100);
    }
    if (!w) return 1;
    for (i = 2; i < argc; i++) {
        UINT vk = argv[i][0] == '0' && argv[i][1] == 'x' ? strtoul(argv[i] + 2, NULL, 16) : (UINT)(argv[i][0] & ~0x20);
        UINT scan = MapVirtualKeyA(vk, 0);
        Sleep(delay);
        PostMessageA(w, WM_KEYDOWN, vk, 1 | (scan << 16));
        PostMessageA(w, WM_CHAR, vk | 0x20, 1 | (scan << 16));
        Sleep(80);
        PostMessageA(w, WM_KEYUP, vk, 1 | (scan << 16) | 0xC0000000);
    }
    return 0;
}
