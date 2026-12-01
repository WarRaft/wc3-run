#!/bin/sh
# The VM's screen (its desktop session) to $1.
ssh -n -o BatchMode=yes -o LogLevel=ERROR wc3vm 'del C:\Games\shot.png 2>nul & schtasks /create /tn wc3shot /tr "powershell -NoProfile -WindowStyle Hidden -ExecutionPolicy Bypass -File C:\Games\shot.ps1" /sc once /st 00:00 /it /f >nul 2>&1 & schtasks /run /tn wc3shot >nul'
sleep 4
scp -q -o BatchMode=yes -o LogLevel=ERROR wc3vm:C:/Games/shot.png "$1"
