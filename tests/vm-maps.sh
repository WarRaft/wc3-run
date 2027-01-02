#!/bin/sh
# Maps of tests/maps/reforged.sh run by our binary in a virtual machine, on
# Windows (`wc3vm`) or Linux (`wc3linux`): each played, its replay (every
# turn's checksum) and the save it made of itself loaded, the lines the same as
# here on the Mac (tests/maps/<map>/build/ours.txt: run reforged.sh first).
# The way to try what a release ships: wc3-rs's extension/bin/wc3-windows.exe,
# wc3-linux.
#   tests/vm-maps.sh windows|linux <binary (wc3 or wc3-run)> <map>...
# `quit` for a map: F10, End Game, Quit Mission, the menu's Quit: a clean end.
# KEEP=1 leaves its logs there.
# Linux draws by llvmpipe's Vulkan: by the machine's OpenGL (virgl, the Mac's
# driver behind it) Parallels itself was brought down (2026-12-31).
# Drawn there by the processor, so plainly (no smoothing, no shadows): a press
# of `keys` takes six frames.
# BACKEND=gl to try it all the same. DISPLAY_OF=wayland-9: another screen than
# the desktop's, one with no monitor (nobody signed in there):
#   LIBGL_ALWAYS_SOFTWARE=1 dbus-run-session -- gnome-shell --headless --no-x11 --wayland --virtual-monitor 1280x1024 --wayland-display wayland-9
# Ours there: C:\Games\vm-maps, ~/vm-maps; the game's copy is the machine's,
# what's put in it is taken away after.
set -eu
os=$1 bin=$2
shift 2
cd "$(dirname "$0")/.."
name=$(basename "$bin")
case $name in wc3-run*) sub= ;; *) sub=run ;; esac
if [ "$os" = windows ]; then
    host=wc3vm
    vm() { ssh -n -o BatchMode=yes -o LogLevel=ERROR wc3vm "$@"; }
    if vm 'tasklist /fi "imagename eq war3.exe"' | grep -qi war3.exe; then echo "the VM already runs war3.exe" >&2; exit 1; fi
    vm 'mkdir C:\Games\vm-maps 2>nul & exit 0'
    unpack='tar -xf - -C C:/Games/vm-maps'
else
    host=wc3linux
    vm() { ssh -n -o BatchMode=yes wc3linux "$@"; }
    vm 'mkdir -p ~/vm-maps'
    unpack='tar -xf - -C ~/vm-maps'
fi
to=$(mktemp -d)
trap 'rm -rf "$to"' EXIT
cp "$bin" "$to/$name"
chmod +x "$to/$name"
for m in "$@"; do
    [ "$m" = quit ] && continue
    [ -s "tests/maps/$m/build/ours.txt" ] || { echo "$m: no lines from the Mac (reforged.sh)" >&2; exit 1; }
    cp "tests/maps/$m/build/$m.w3x" "$to/"
    if [ -f "tests/maps/$m/keys" ]; then grep -v '^#' "tests/maps/$m/keys" | tr '\n' ';' > "$to/$m.keys"; else : > "$to/$m.keys"; fi
done
COPYFILE_DISABLE=1 tar -C "$to" -cf - . | ssh -o BatchMode=yes -o LogLevel=ERROR $host "$unpack"

# <name of the log> <-loadfile> <WC3RUN_SCRIPT, a file of it or -> <seconds at most> <file awaited, in the game's folder, or ->
play_windows() {
    cat > "$to/run.ps1" <<P
Set-Location C:\Games\vm-maps
\$env:WC3RUN_BACKGROUND='1'; \$env:WC3RUN_PRELOAD='1'; \$env:WC3RUN_ACTIVE='1'; \$env:WC3RUN_DESYNC='1'; \$env:WC3RUN_SIZE='1024x768'; \$env:RUST_LOG='wc3_run=info'
if ('$3' -ne '-') { \$env:WC3RUN_SCRIPT = (Get-Content -Raw '$3').Trim() }
\$p = Start-Process -PassThru -NoNewWindow -FilePath 'C:\Games\vm-maps\\$name' -ArgumentList '$sub "C:\Games\WC3\War3.exe" -window -loadfile "$2"' -RedirectStandardError '$1.log' -RedirectStandardOutput '$1.out'
\$null = \$p.Handle
\$i = 0
while (-not \$p.HasExited -and \$i -lt $4) { Start-Sleep 1; \$i++; if ('$5' -ne '-' -and (Test-Path 'C:\Games\WC3\\$5') -and (Get-Item 'C:\Games\WC3\\$5').Length -gt 0) { Start-Sleep $6; break } }
if (\$p.HasExited) { "exit \$(\$p.ExitCode) after \$i s" | Out-File -Encoding ascii '$1.end' } else { Stop-Process -Id \$p.Id -Force; "stopped after \$i s" | Out-File -Encoding ascii '$1.end' }
P
    ssh -o BatchMode=yes -o LogLevel=ERROR wc3vm 'cmd /c "more > C:\Games\vm-maps\run.ps1"' < "$to/run.ps1"
    vm "del C:\\Games\\vm-maps\\$1.end 2>nul & schtasks /create /tn vmmaps /tr \"powershell -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File C:\\Games\\vm-maps\\run.ps1\" /sc once /st 00:00 /it /f >nul 2>&1 & schtasks /run /tn vmmaps >nul"
    i=0
    until vm "type C:\\Games\\vm-maps\\$1.end 2>nul" | grep -q s; do i=$((i + 2)); [ $i -lt $(($4 + 30)) ] || break; sleep 2; done
}
if [ -n "${DISPLAY_OF:-}" ]; then
    # (Its bus isn't the desktop's: the game asks none.)
    screen="WAYLAND_DISPLAY=$DISPLAY_OF DBUS_SESSION_BUS_ADDRESS=unix:path=/nonexistent"
else
    screen="WAYLAND_DISPLAY=wayland-0 DISPLAY=:0 DBUS_SESSION_BUS_ADDRESS=unix:path=/run/user/1000/bus"
fi
play_linux() {
    cat > "$to/run.sh" <<P
cd ~/vm-maps
export WC3RUN_BACKGROUND=1 WC3RUN_PRELOAD=1 WC3RUN_ACTIVE=1 WC3RUN_DESYNC=1 WC3RUN_SIZE=1024x768 WC3RUN_MSAA=1 WC3RUN_ANISO=1 WC3RUN_SHADOWS=0 WC3RUN_SSAO=0 WC3RUN_CONTACT=0 WC3RUN_REFLECTIONS=0 RUST_LOG=wc3_run=info WGPU_BACKEND=${BACKEND:-vulkan} XDG_RUNTIME_DIR=/run/user/1000 $screen
[ '$3' = - ] || export WC3RUN_SCRIPT="\$(cat '$3')"
./$name $sub ~/Games/WC3/War3.exe -window -loadfile '$2' > '$1.log' 2>&1 < /dev/null &
p=\$! i=0
while kill -0 \$p 2>/dev/null && [ \$i -lt $4 ]; do sleep 1; i=\$((i + 1)); [ '$5' != - ] && [ -s "\$HOME/Games/WC3/$(printf %s "$5" | tr '\\' /)" ] && { sleep $6; break; }; done
if kill -0 \$p 2>/dev/null; then kill \$p; wait \$p; echo "stopped after \$i s"; else wait \$p; echo "exit \$? after \$i s"; fi > '$1.end' 2>/dev/null
P
    ssh -o BatchMode=yes wc3linux 'cat > ~/vm-maps/run.sh; sh ~/vm-maps/run.sh' < "$to/run.sh"
}
play() { if [ "$os" = windows ]; then play_windows "$@"; else play_linux "$@"; fi; }
# <a file of the game's folder, \ in it>: to stdout; taken away; there and not empty
get() { if [ "$os" = windows ]; then vm "type \"C:\\Games\\WC3\\$1\" 2>nul" || :; else vm "cat ~/Games/WC3/'$(printf %s "$1" | tr '\\' /)' 2>/dev/null" || :; fi; }
drop() { if [ "$os" = windows ]; then vm "del \"C:\\Games\\WC3\\$1\" 2>nul & exit 0"; else vm "rm -f ~/Games/WC3/'$(printf %s "$1" | tr '\\' /)'"; fi; }
ours() { if [ "$os" = windows ]; then vm "type \"C:\\Games\\vm-maps\\$1\" 2>nul" | tr -d '\r' || :; else vm "cat ~/vm-maps/'$1' 2>/dev/null" || :; fi; }
put() { if [ "$os" = windows ]; then vm "mkdir C:\\Games\\WC3\\Maps\\Test 2>nul & copy /y C:\\Games\\vm-maps\\$1 C:\\Games\\WC3\\Maps\\Test\\ >nul"; else vm "mkdir -p ~/Games/WC3/Maps/Test && cp ~/vm-maps/$1 ~/Games/WC3/Maps/Test/"; fi; }
move() { if [ "$os" = windows ]; then vm "move /y \"C:\\Games\\WC3\\$1\" \"C:\\Games\\WC3\\$2\" >nul 2>&1 & exit 0"; else vm "mv ~/Games/WC3/'$(printf %s "$1" | tr '\\' /)' ~/Games/WC3/'$(printf %s "$2" | tr '\\' /)' 2>/dev/null || :"; fi; }

last='Replay\LastReplay.w3g'
move "$last" 'Replay\vm-maps-was.w3g'
bad=0
for m in "$@"; do
    if [ "$m" = quit ]; then
        printf '%s' '+4000ms:key 79;+6000ms:key 45;+8000ms:key 51;+14000ms:key 1B;+20000ms:key 51' > "$to/quit.keys"
        if [ "$os" = windows ]; then ssh -o BatchMode=yes -o LogLevel=ERROR wc3vm 'cmd /c "more > C:\Games\vm-maps\quit.keys"' < "$to/quit.keys"; else ssh wc3linux 'cat > ~/vm-maps/quit.keys' < "$to/quit.keys"; fi
        play quit 'Maps\Melee\(2)BootyBay.w3m' quit.keys 90 - 0
        end=$(ours quit.end)
        if [ "${end%% after*}" = "exit 0" ] && ours quit.log | grep -aq 'GameMain returned 0x0'; then echo "quit: $end"; else echo "quit: BAD: $end"; ours quit.log | tail -5 | cut -c1-200; bad=1; fi
        continue
    fi
    lines="Logs\\wc3run-$m.txt" save="Save\\Profile1\\CustomSaves\\$m\\$m.w3z" replay="Replay\\wc3run-$m.w3g"
    put "$m.w3x"
    keys=$m.keys
    [ -s "$to/$m.keys" ] || keys=-
    said=
    drop "$save"
    for how in ours replayed loaded; do
        drop "$lines"
        case $how in
        ours) drop "$last"; play "$m-$how" "Maps\\Test\\$m.w3x" "$keys" 150 "$last" 2; move "$last" "$replay" ;;
        replayed) play "$m-$how" "$replay" - 150 "$lines" 12 ;;
        loaded) play "$m-$how" "$save" "$keys" 150 "$lines" 3 ;;
        esac
        get "$lines" | tr -d '\r' | sed -n 's/.*Preload( "\(.*\)" ).*/\1/p' > "$to/$m-$how.txt"
        if diff "tests/maps/$m/build/ours.txt" "$to/$m-$how.txt" > "$to/$m-$how.diff"; then said="$said $how: the same;"; else said="$said $how: NOT the same;"; bad=1; head -6 "$to/$m-$how.diff" | cut -c1-200; fi
        ours "$m-$how.log" | grep -aE 'ERROR|panicked|turn .* differs' | head -3 | cut -c1-200 && bad=1
    done
    turns=$(ours "$m-replayed.log" | grep -a 'desync check' | tail -1 | grep -oE '[0-9]+ turns the same(, [0-9]+ different)?' || echo 'no turns')
    case $turns in *", 0 different" | *"turns the same") ;; *) bad=1 ;; esac
    echo "$m:$said $turns"
    drop "Maps\\Test\\$m.w3x"; drop "$lines"; drop "$replay"; drop "$save"
done
drop "$last"
move 'Replay\vm-maps-was.w3g' "$last"
[ -n "${KEEP:-}" ] && exit $bad
if [ "$os" = windows ]; then vm 'schtasks /delete /tn vmmaps /f >nul 2>&1 & rmdir /s /q C:\Games\vm-maps & exit 0'; else vm 'rm -r ~/vm-maps'; fi
exit $bad
