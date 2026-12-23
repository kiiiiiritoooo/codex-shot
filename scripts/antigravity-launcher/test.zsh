#!/bin/zsh -f
# SPDX-License-Identifier: GPL-3.0-or-later
# No app is opened and no network request is made in this test.
set -e
src="$(cd "$(dirname "$0")" && pwd)/launcher"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
export HOME="$work/Home With Spaces"
conf="$HOME/Library/Application Support/io.github.clash-verge-rev.clash-verge-rev"
mkdir -p "$conf" "$HOME/Applications/Antigravity.app/Contents/MacOS"
touch "$HOME/Applications/Antigravity.app/Contents/MacOS/Antigravity"
chmod 755 "$HOME/Applications/Antigravity.app/Contents/MacOS/Antigravity"
run_launcher() (
    set +e
    function plutil { print -r -- com.google.antigravity; }
    function nc { [[ "$mode" != offline ]]; }
    function open { printf '%s\n' "$@" >>"$work/calls"; }
    function curl { printf '%s\n' "$@" >>"$work/check"; }
    function ps {
        if [[ "$mode" = running || "$mode" = unproxied ]]; then
            if [[ "$1" = -axo ]]; then
                print -r -- " 999 $target/Contents/MacOS/Antigravity"
            elif [[ "$mode" = running ]]; then
                print -r -- "Antigravity --proxy-server=$proxy --proxy-bypass-list=local"
            fi
        fi
        return 0
    }
    function sleep { :; }
    function scutil { :; }
    function osascript { return 99; }
    source "$src" "$@"
)
function contains {
    grep -Fqx -- "$1" "$work/calls" || { print -u2 -- "Missing argument $1"; exit 1; }
}
mode=cold
print -r -- 'mixed-port: 16739' > "$conf/clash-verge.yaml"
run_launcher --background
contains -g
for key in HTTP_PROXY HTTPS_PROXY ALL_PROXY http_proxy https_proxy all_proxy; do
    contains "$key=http://127.0.0.1:16739"
done
contains --proxy-server=http://127.0.0.1:16739
for key in localhost '.local' 127.0.0.0/8 10.0.0.0/8 172.16.0.0/12 192.168.0.0/16; do
    [[ $(grep -F -- "$key" "$work/calls" | wc -l) -eq 3 ]]
done
local_only="localhost,127.0.0.1,::1,local,.local,127.0.0.0/8,10.0.0.0/8,172.16.0.0/12,192.168.0.0/16,169.254.0.0/16"
browser_only="<local>;localhost;*.local;127.0.0.0/8;[::1];10.0.0.0/8;172.16.0.0/12;192.168.0.0/16;169.254.0.0/16"
contains "NO_PROXY=$local_only"
contains "no_proxy=$local_only"
contains "--proxy-bypass-list=$browser_only"
rm "$work/calls"

# A domain is data only. Do not accept flags, shell syntax or a global wildcard.
bypass_file="$HOME/Library/Application Support/CodexShot/Antigravity/bypass-domains.txt"
mkdir -p "${bypass_file:h}"
printf '%s\n' '# local overrides' '' '  Example.ORG  ' 'example.org' '*' '*.invalid' \
    'x.test;*' 'bad,domain.test' 'https://invalid.test' 'a..test' '-leading.test' \
    'trailing-.test' 'ws space.test' > "$bypass_file"
printf '%s' 'team.example.net' >> "$bypass_file"
run_launcher --background
for key in NO_PROXY no_proxy; do
    contains "$key=$local_only,example.org,.example.org,team.example.net,.team.example.net"
done
contains "--proxy-bypass-list=$browser_only;example.org;*.example.org;team.example.net;*.team.example.net"
rm "$work/calls"
mode=running
run_launcher --background
[[ ! -e "$work/calls" ]]
mode=unproxied
if run_launcher --background 2>/dev/null; then exit 1; else [[ $? -eq 2 ]]; fi
[[ ! -e "$work/calls" ]]
mode=offline
if run_launcher --background 2>/dev/null; then exit 1; else [[ $? -eq 1 ]]; fi
if [[ -e "$work/calls" ]] && grep -q 'Antigravity' "$work/calls"; then exit 1; fi
mode=cold
print -r -- 'mixed-port: 65536' > "$conf/clash-verge.yaml"
run_launcher --check
grep -Fqx 'http://127.0.0.1:7897' "$work/check"
print -r -- 'PASS Antigravity proxy settings, default/custom bypasses, existing app, offline and invalid port'
