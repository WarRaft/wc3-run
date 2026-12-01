#!/bin/sh
# A game of a .wgc played in the VM for <seconds>, ended from the menu, its
# replay fetched: record.sh <file.wgc> <seconds> <out.w3g>
here=$(cd "$(dirname "$0")" && pwd)
ssh="ssh -n -o BatchMode=yes -o LogLevel=ERROR wc3vm"
scp -q -o BatchMode=yes -o LogLevel=ERROR "$1" wc3vm:C:/Games/WC3/Maps/Test/record.wgc || exit 1
$ssh 'del C:\Games\WC3\Replay\LastReplay.w3g 2>nul & schtasks /create /tn wc3 /tr "C:\Games\run.cmd Maps\Test\record.wgc" /sc once /st 00:00 /it /f >nul 2>&1 & schtasks /run /tn wc3 >nul'
sleep "$2"
# F10, End Game, Exit Program, Exit.
"$here/keys.sh" 1500 0x79 E X X
i=0
while $ssh 'tasklist | findstr /i war3.exe' > /dev/null && [ $i -lt 30 ]; do sleep 1; i=$((i + 1)); done
sleep 2
scp -q -o BatchMode=yes -o LogLevel=ERROR wc3vm:C:/Games/WC3/Replay/LastReplay.w3g "$3" && echo "$3"
