#!/usr/bin/env bash
# Ubuntu's packages on a GitHub runner: apt.sh <package>... . A mirror that
# hangs (half an hour once) is given up and asked again; downloaded first,
# so what's stopped is never an installation half done.
set -euo pipefail
apt() { sudo timeout "$1" apt-get -q -o Acquire::Retries=3 -o Acquire::http::Timeout=20 -o Acquire::https::Timeout=20 "${@:2}"; }
for try in 1 2 3 4; do
    if apt 90 update && apt 180 install -y --download-only "$@"; then
        apt 600 install -y "$@"
        exit
    fi
    echo "apt.sh: try $try failed" >&2
done
exit 1
