#!/usr/bin/env bash
set -euo pipefail
tmp=$(mktemp -d)
trap 'rm -rf -- "$tmp"' EXIT
cp "$1" "$tmp/Test image.AppImage"
cd "$tmp"
export HOME=$tmp XDG_CONFIG_HOME=$tmp/config XDG_DATA_HOME=$tmp/data XDG_CACHE_HOME=$tmp/cache
export XDG_STATE_HOME=$tmp/state
export QT_QPA_PLATFORM=${QT_QPA_PLATFORM:-wayland}
for check in language ssd-grid ssd; do
    "./Test image.AppImage" "--$check-check"
done
cat > hdd.json <<JSON
{"path":"$tmp/hdd","name":"Disposable HDD","count":2,"config":{
 "capacity":8388608,"sector":512,"rpm":7200,"heads":1,"cache":0,
 "accel":18000,"brake":18000,"density":8000,"diameter":95,"inner":15,
 "head_rate":300000000,"motor_accel":14400,"motor_brake":14400,
 "pitch":0.085,"queue":64,"settle":0.0003,"speed":1200,
 "weak_retries":1,"weak_start":70,"wear_enabled":false,
 "wear_limit":10000,"wear_spread":20}}
JSON
"./Test image.AppImage" --create-project hdd.json --smoke
"./Test image.AppImage" --project "$tmp/hdd" --language en --ui-check
log=$XDG_STATE_HOME/MStorageEmulator/logs/session.log
grep -q 'engine create ok' "$log"
grep -q 'engine open ok' "$log"
grep -q 'session end' "$log"
[[ $(stat -c %a "$log") == 600 ]]
if grep -Fq -e "$tmp" -e 'Disposable HDD' "$log"; then
    echo "Unexpected project information in diagnostic log" >&2
    exit 1
fi
echo 'PASS: private session log, project creation and reopen, no test path or name'
