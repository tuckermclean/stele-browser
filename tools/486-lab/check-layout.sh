set -eu
bin=$1
for fixture in kitchen-sink httpforever;do
 log=$(M15_PROFILE=1 "$bin" --headless --dump-text "fixtures/$fixture.html" 2>&1 >/dev/null)
 n=$(printf '%s\n' "$log" |grep -c 'cascade_us=')
 echo "$fixture: $n cascades for a fixed terminal"
 test "$n" = 1
done
