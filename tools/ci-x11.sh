#!/usr/bin/env bash
# This test must never run on an interactive desktop. It is called by
# native-ci.sh inside a throwaway Xvfb server and private D-Bus session.
set -euo pipefail
test "${GITHUB_ACTIONS:-}" = true
test "${EASYSTT_RUNNER:-}" = github-hosted
[[ $DISPLAY =~ ^:[0-9]+$ ]]
pgrep -f "^Xvfb $DISPLAY " >/dev/null || pgrep -f "^/usr/bin/Xvfb $DISPLAY " >/dev/null
root=$PWD
work=$(mktemp -d "$RUNNER_TEMP/easystt.XXXXXX")
cd "$work"
export HOME="$work" XDG_RUNTIME_DIR="$work/runtime" XDG_DATA_HOME="$work/data"
export XDG_CONFIG_HOME="$work/config" GDK_BACKEND=x11 EASYSTT_UI_TEST=1
if [[ $1 == *fallback ]]; then export NO_AT_BRIDGE=1; else unset NO_AT_BRIDGE; fi
echo "Testing $1"
mkdir -p "$XDG_DATA_HOME/easystt" "$XDG_RUNTIME_DIR" "$XDG_CONFIG_HOME"
chmod 700 "$XDG_RUNTIME_DIR"
cp -R "$root/target/checks/models" "$XDG_DATA_HOME/easystt/models"
live=false
if [[ $1 == live* ]]; then live=true; fi
printf '{"setup":true,"locale":"En","start_hidden":false,"live_typing":%s}\n' "$live" > "$XDG_DATA_HOME/easystt/settings.json"
cc -o fixture-field "$root/tools/ci-field.c" $(pkg-config --cflags --libs gtk+-3.0)
pulseaudio --start --exit-idle-time=-1 --log-target=file:"$work/pulse.log"
pactl load-module module-null-sink sink_name=easystt rate=48000 channels=2
pactl set-default-sink easystt
pactl set-default-source easystt.monitor
cat > "$HOME/.asoundrc" <<'ALSA'
pcm.!default {
    type pulse
    device "easystt.monitor"
}
ctl.!default { type pulse }
ALSA
pactl list sources short
"$root/target/release/EasySTT" >desktop.log 2>&1 &
app=$!
sleep 1
./fixture-field >field.log 2>&1 &
field=$!
trap 'kill "$app" "$field" 2>/dev/null || true; pulseaudio --kill || true' EXIT
trap 'cat desktop.log field.log; if [[ -f fixture-typed.txt ]]; then head -c 260 fixture-typed.txt; fi' ERR
sleep 1
kill -0 "$app"
id=$(xdotool search --name '^EasySTT fixture field$' | head -1)
xdotool windowfocus --sync "$id"
sleep .5
test "$(xdotool getwindowfocus)" = "$id"
xmodmap -pke >before.keys
xdotool keydown ctrl keydown shift keydown space
sleep 1
pactl list source-outputs short | tee inputs.txt
test -s inputs.txt
paplay --device=easystt "$root/target/checks/uk.wav" &
player=$!
if [[ $1 == live ]]; then
    # Check the other application's text twice while audio is still playing
    # and before releasing any part of the hotkey.
    prefix=''
    for i in {1..120}; do
        if [[ -s fixture-typed.txt ]]; then
            now=$(cat fixture-typed.txt)
            if [[ -z $prefix ]]; then prefix=$now
            elif [[ $now == "$prefix"* && $now != "$prefix" ]]; then break; fi
        fi
        sleep .1
    done
    test -n "$prefix" && test "$now" != "$prefix" || { cat desktop.log; exit 1; }
    kill -0 "$player"
    test "$(xdotool getwindowfocus)" = "$id"
    test "$(xclip -o -selection clipboard)" = "easystt-original-clipboard-42"
    echo "Live dictation grew in the focused field while the shortcut was still held."
fi
wait "$player"
if [[ $1 != live ]]; then test ! -s fixture-typed.txt; fi
sleep .3
xdotool keyup space keyup shift keyup ctrl
for i in {1..140}; do
    expected=$(sed -n 's/^Expected characters: //p' desktop.log | tail -1)
    if [[ -s fixture-typed.txt ]] && [[ $(wc -m <fixture-typed.txt) == "$expected" ]]; then break; fi
    sleep .1
done
sleep .4
cat desktop.log
if [[ $1 == *fallback ]]; then grep -q 'Using X11 fallback' desktop.log; else grep -q 'AT-SPI insertion: 1' desktop.log; fi
test "$(xdotool getwindowfocus)" = "$id"
test "$(xclip -o -selection clipboard)" = "easystt-original-clipboard-42"
xmodmap -pke >after.keys
cmp before.keys after.keys
test ! -f "$XDG_DATA_HOME/easystt/history.dat"
grep -q 'Веселка' fixture-typed.txt
test "$(grep -o 'Веселка' fixture-typed.txt | wc -l)" = 1
test "$(wc -m < fixture-typed.txt)" = "$expected"
test "$(sha256sum fixture-typed.txt | cut -d ' ' -f1)" = "$(sed -n 's/^Fixture digest: //p' desktop.log)"
test "$(wc -m < fixture-typed.txt)" -gt 85
echo "Xvfb dictation passed. Byte-exact Unicode insertion, unchanged focus, keyboard mapping and clipboard."
