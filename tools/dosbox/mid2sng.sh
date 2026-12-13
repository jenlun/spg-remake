#!/bin/sh
# mid2sng.sh NAME OUT : load C:\VOYETRA\NAME.MID into a fresh SpG, save as OUT.SNG
W=$(cd "$(dirname "$0")" && pwd)
q=$(echo "$1" | tr 'A-Z' 'a-z' | sed 's/./& /g'); o=$(echo "$2" | tr 'A-Z' 'a-z' | sed 's/./& /g')
K=""; for i in $(seq 1 30); do K="$K ,"; done
K="$K f , , m , , m , , , q $q enter , , l , , enter , , , b , , , , , , , , , , , , , , f , , , m , , m , , m , , m , , , s , , $o enter , , , , , , , , , , esc , , f10 , q , , ,"
"$W/run.sh" 80 "c:\\voyetra\\seq /ega" $K > /dev/null 2>&1
find "$W/c" -iname "$2.SNG" -exec ls -la {} \;
