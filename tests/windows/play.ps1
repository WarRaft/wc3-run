# The steps of a map's `keys` (WC3RUN_SCRIPT's: down, up, key, move, click,
# rclick, mclick, type; others are passed by) given to the game's window by
# Windows itself, its times counted from <after> ms on.
#   play.ps1 <the keys file> <after ms>
param([string]$file, [int]$after)
Add-Type -Namespace W -Name P -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(System.IntPtr h);
[DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
[DllImport("user32.dll")] public static extern void mouse_event(int f, int x, int y, int d, int e);
[DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, int f, int e);
[DllImport("user32.dll")] public static extern uint MapVirtualKey(uint vk, uint how);
[DllImport("user32.dll")] public static extern bool GetClientRect(System.IntPtr h, out RECT r);
[DllImport("user32.dll")] public static extern bool ClientToScreen(System.IntPtr h, ref POINT p);
public struct RECT { public int l, t, r, b; }
public struct POINT { public int x, y; }
'@
[W.P]::SetProcessDPIAware() | Out-Null
$clock = [Diagnostics.Stopwatch]::StartNew()
while (-not ($h = (Get-Process war3 -ErrorAction SilentlyContinue | Select-Object -First 1).MainWindowHandle) -and $clock.ElapsedMilliseconds -lt 30000) { Start-Sleep -Milliseconds 100 }
[W.P]::SetForegroundWindow($h) | Out-Null
function Key([int]$vk, [int]$up) {
  # The right Shift, Ctrl, Alt are told by their scan code, the arrows by the extended flag.
  $ext = if (($vk -ge 0x21 -and $vk -le 0x2E) -or $vk -eq 0xA3 -or $vk -eq 0xA5) { 1 } else { 0 }
  [W.P]::keybd_event($vk, [W.P]::MapVirtualKey($vk, 0), $ext + 2 * $up, 0)
}
function Point($x, $y) {
  $r = New-Object W.P+RECT; $p = New-Object W.P+POINT
  [W.P]::GetClientRect($h, [ref]$r) | Out-Null; [W.P]::ClientToScreen($h, [ref]$p) | Out-Null
  [W.P]::SetCursorPos($p.x + [int]($r.r * [double]$x), $p.y + [int]($r.b * [double]$y)) | Out-Null
}
$buttons = @{ click = 2; rclick = 8; mclick = 32 }
foreach ($line in Get-Content $file) {
  if ($line -notmatch '^\+(\d+)ms:(\w+) (.+)$') { continue }
  $at = $after + [int]$Matches[1]; $what = $Matches[2]; $of = $Matches[3].Trim()
  $left = $at - $clock.ElapsedMilliseconds
  if ($left -gt 0) { Start-Sleep -Milliseconds $left }
  switch ($what) {
    'down' { Key ([Convert]::ToInt32($of, 16)) 0 }
    'up' { Key ([Convert]::ToInt32($of, 16)) 1 }
    'key' { $k = [Convert]::ToInt32($of, 16); Key $k 0; Start-Sleep -Milliseconds 40; Key $k 1 }
    'type' { foreach ($c in $of.ToUpper().ToCharArray()) { Key ([int]$c) 0; Start-Sleep -Milliseconds 40; Key ([int]$c) 1 } }
    'move' { $x, $y = $of -split ' '; Point $x $y }
    { $buttons[$_] } { $x, $y = $of -split ' '; Point $x $y; Start-Sleep -Milliseconds 60; [W.P]::mouse_event($buttons[$what], 0, 0, 0, 0); Start-Sleep -Milliseconds 60; [W.P]::mouse_event(2 * $buttons[$what], 0, 0, 0, 0) }
  }
}
