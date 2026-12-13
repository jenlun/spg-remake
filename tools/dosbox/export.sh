#!/bin/sh
# export.sh SONG OUTNAME  -> exports SONG (.SNG in songs dir) to OUTNAME.MID (type 1, all, ignore, verbose)
W=$(cd "$(dirname "$0")" && pwd)
song=$1; out=$2
K=""; for i in $(seq 1 30); do K="$K ,"; done
letters=$(echo "$out" | tr 'A-Z' 'a-z' | sed 's/./& /g')
K="$K f , , m , , m , , s , , $letters enter , , , 1 , , a , , i , , , v , , , , , , , , , , , , , , , , , , esc , , f10 , q , , , , ,"
"$W/run.sh" 80 "c:\\voyetra\\seq /ega $song" $K > /dev/null 2>&1
ls -la "$W/c/VOYETRA/$(echo $out | tr a-z A-Z).MID"
