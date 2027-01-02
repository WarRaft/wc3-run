#!/bin/sh
# A test map of tests/maps/reforged.sh run on UjAPI in the Windows VM, started
# as its own launcher does (some of UjAPI works only so, docs/reforged-api.md)
# by ujapi-test's (build/win/launcher.exe: UjAPI's takes no -loadfile on to the
# game). A JASS map's: one of AngelScript stays in the menu so. Its lines
# (Logs\wc3run-<map>.txt) on the screen: into the map's ujapi/lines.txt, if
# they differ from the emulator's.
# A map with a file `keys` has the player's steps from it (play.ps1), counted
# from KEYS_AT ms (10000) after the game's window: when the map is seen there.
#   [KEYS_AT=<ms>] tests/windows/ujapi.sh <map> [<seconds, 60>]
# The game is ujapi-test's copy (C:\Games\ujapi-test\WC3); ours there:
# C:\Games\ujapi-lines, taken away after.
set -eu
map=$1 secs=${2:-60}
cd "$(dirname "$0")/../.."
file=tests/maps/$map/build/$map-ujapi.w3x
rel=../ujapi-test/release/$(cat ../ujapi-test/release/current)
[ -f "$file" ] || { echo "no $file: build tests/maps/$map/ujapi" >&2; exit 1; }
vm() { ssh -n -o BatchMode=yes -o LogLevel=ERROR wc3vm "$@"; }
if vm 'tasklist /fi "imagename eq war3.exe"' | grep -qi war3.exe; then echo "the VM already runs war3.exe" >&2; exit 1; fi
to=$(mktemp -d)
launcher=../ujapi-test/build/win/launcher.exe
[ -f "$launcher" ] || { echo "no $launcher: ../ujapi-test/tests.sh builds it" >&2; exit 1; }
cp -R "$rel/UjAPIFiles" "$launcher" "$to/"
cp "$file" "$to/map.w3x"
play=
if [ -f "tests/maps/$map/keys" ]; then
    cp "tests/maps/$map/keys" "$to/keys.txt"
    cp tests/windows/play.ps1 "$to/"
    play="@start /b powershell -NoProfile -ExecutionPolicy Bypass -File play.ps1 keys.txt ${KEYS_AT:-10000}"
fi
cat > "$to/run.cmd" <<C
@cd /d %~dp0
@copy /y map.w3x C:\\Games\\ujapi-test\\WC3\\Maps\\Test\\$map-ujapi.w3x >nul
$play
@rem (Its second library, its tests' own: any that does nothing.)
@copy /y C:\\Windows\\SysWOW64\\version.dll tests.dll >nul
@launcher.exe C:\\Games\\ujapi-test\\WC3 Maps\\Test\\$map-ujapi.w3x $secs NoSuchNative >launcher.log 2>&1
C
vm "mkdir C:\\Games\\ujapi-lines 2>nul & del C:\\Games\\ujapi-test\\WC3\\Logs\\wc3run-$map.txt 2>nul & exit 0"
COPYFILE_DISABLE=1 tar -C "$to" -cf - . | ssh -o BatchMode=yes -o LogLevel=ERROR wc3vm 'tar -xf - -C C:/Games/ujapi-lines'
rm -r "$to"
vm 'schtasks /create /tn ujapilines /tr "cmd /c C:\Games\ujapi-lines\run.cmd" /sc once /st 00:00 /it /f >nul 2>&1 & schtasks /run /tn ujapilines >nul'
i=0
until vm "type C:\\Games\\ujapi-test\\WC3\\Logs\\wc3run-$map.txt 2>nul" | grep -q PreloadEnd; do
    i=$((i + 2)); [ $i -lt "$secs" ] || { echo "no lines in $secs s" >&2; break; }
    sleep 2
done
vm "type C:\\Games\\ujapi-test\\WC3\\Logs\\wc3run-$map.txt 2>nul" | tr -d '\r' | sed -n 's/.*Preload( "\(.*\)" ).*/\1/p'
# Only what was started from our folders is ended.
vm 'powershell -NoProfile -Command "Get-Process | Where-Object { $_.Path -like \"C:\Games\ujapi-test\WC3\*\" -or $_.Path -like \"C:\Games\ujapi-lines\*\" } | Stop-Process -Force; Start-Sleep 1" & schtasks /delete /tn ujapilines /f >nul 2>&1 & rmdir /s /q C:\Games\ujapi-lines & del C:\Games\ujapi-test\WC3\Maps\Test\'"$map"'-ujapi.w3x & exit 0'
