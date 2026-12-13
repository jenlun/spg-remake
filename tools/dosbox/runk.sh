#!/bin/sh
# runk.sh T "dos cmd" "key spec"  -- like run.sh but keys come from HARN.COM's script
W=$(cd "$(dirname "$0")" && pwd)
T=$1; CMD=$2; SPEC=$3
python3 -I "$W/keys.py" "$W/c/KEYS.BIN" "$SPEC" > /dev/null || exit 1
rm -f "$W/lpt1.txt"
cat > "$W/run.conf" <<CONF
[sdl]
output=surface
[dosbox]
memsize=16
[cpu]
cycles=max
[parallel]
parallel1=file file:$W/lpt1.txt timeout:900000
[autoexec]
mount c "$W/c"
c:
harn
$CMD
CONF
cd "$W" || exit 1
dosbox-x -conf run.conf -fastlaunch -time-limit "$T" > run.log 2>&1 &
pid=$!
( n=0; while [ $n -lt $((T + 5)) ] && kill -0 $pid 2>/dev/null; do sleep 1; n=$((n+1)); done; kill -9 $pid 2>/dev/null ) &
wait $pid 2>/dev/null
pkill -9 -f "dosbox-x -conf run.conf" 2>/dev/null
