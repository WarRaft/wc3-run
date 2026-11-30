/* atoi as Visual C++ 2005's CRT has it (the game's S2I calls MSVCR80's
   atoi; /MT links the same CRT's code statically, so Wine's own msvcr80
   isn't in the way): each argument's value, a line each. */
#include <stdio.h>
#include <stdlib.h>
int main(int argc, char **argv) {
    int i;
    for (i = 1; i < argc; i++)
        printf("%s\t%d\n", argv[i], atoi(argv[i]));
    return 0;
}
