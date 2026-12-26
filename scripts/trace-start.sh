#!/bin/bash
# Temporary (see .github/workflows/trace.yml). usage: trace-start.sh [app]
app=${1:-$(dirname "$0")/../target/debug/lexi-app}
export LEXI_SMOKE=1
T=/tmp/trace; mkdir -p $T
now() { date +%s%N; }
run() {
  local name=$1 start; shift; start=$(now)
  timeout 80 xvfb-run -a "$@" "$app" >"$T/$name.log" 2>&1
  echo "$name: exit $?, $(( ($(now) - start) / 1000000 )) ms"
}
echo "== the session"
env | grep -E 'DBUS|XDG|DISPLAY|GTK|GDK|LANG|HOSTNAME' | sort
ls -la /run/user/"$(id -u)" 2>&1 | head -20
cat /etc/hosts; fc-list | wc -l
echo "== starts"
run plain env
run again env
run no-a11y env NO_AT_BRIDGE=1
run no-portal env GTK_USE_PORTAL=0 GDK_DEBUG=no-portals
run no-bus env -u DBUS_SESSION_BUS_ADDRESS XDG_RUNTIME_DIR=/tmp/none
run own-bus dbus-run-session --
run gpu env LEXI_GPU=1
run soft env LIBGL_ALWAYS_SOFTWARE=1
echo "== traced"
run traced strace -f -y -s 200 -ttt -T -o $T/strace.txt
[ -s $T/strace.txt ] || exit 0
echo "-- calls of 4 s and more, first 40, by time"
awk 'match($0, /<[0-9.]+>$/) && substr($0, RSTART+1, RLENGTH-2)+0 >= 4' $T/strace.txt | cut -c1-260 | sort -k2,2 | head -40
echo "-- processes and threads"
grep -E 'execve\(.* = 0|PR_SET_NAME' $T/strace.txt | cut -c1-200 | head -60
echo "-- where nothing at all happened for 2 s, with what was before and after"
sort -s -k2,2 $T/strace.txt | awk '{ if (last && $2 - last > 2) { print "----", $2 - last, "s"; for (i = (n > 14 ? n - 14 : 0); i < n; i++) print substr(b[i % 14], 1, 300); left = 8 } if (left > 0) { print ">", substr($0, 1, 300); left-- } b[n % 14] = $0; n++; last = $2 }' | head -220
gzip -f $T/strace.txt
