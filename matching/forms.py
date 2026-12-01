#!/usr/bin/env python3
# Forms of one software-float function for variants.py, built with the real
# sources around them (the other functions, softfloat_int.cpp's helpers,
# zz_keep.cpp's table: what /LTCG sees in match.py's build):
#   matching/forms.py <out dir> <Name> <forms.json>
# forms.json: {"form name": "CFloat *__fastcall SoftFloat_<Name>(...) {...}"};
# each a folder of <out dir> with softfloat.cpp's SoftFloat_<Name> replaced.
# Then: matching/variants.py <game.dll> <address> <out dir>.
import sys, os, json, shutil, re
here = os.path.dirname(os.path.abspath(__file__))
out, fn, vs = sys.argv[1], sys.argv[2], json.load(open(sys.argv[3]))
src = open(f'{here}/src/softfloat.cpp').read()
start = src.index(f'CFloat *__fastcall SoftFloat_{fn}(')
# the function ends at the first "\n}\n" after it
end = src.index('\n}\n', start) + 3
shutil.rmtree(out, ignore_errors=True)
for name, body in vs.items():
    d = os.path.join(out, name); os.makedirs(d)
    open(f'{d}/softfloat.cpp', 'w').write(src[:start] + body.strip() + '\n' + src[end:])
    for f in ['softfloat_int.cpp', 'zz_keep.cpp', 'random.cpp', 'host.h']:
        shutil.copy(f'{here}/src/{f}', d)
    open(f'{d}/SYMBOL', 'w').write(f'@SoftFloat_{fn}@' + ('12' if fn in ('Add', 'Mul', 'Div') else '8'))
