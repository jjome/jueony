#!/usr/bin/env bash
# Per checklist item, count passed and failed tests whose function name starts with "<id>_".
# Passed comes from "test ... ok" lines; failed comes from the "failures:" name lists that libtest
# prints at the end of each binary, which also cover tests run in isolated child processes whose
# own "FAILED" lands on a separate line. Usage: item-results.sh "ids" log1 [log2 ...]
ids=$1; shift
tmp=$(mktemp -d)
for log in "$@"; do
  [ -f "$log" ] || continue
  grep -aE "^test [A-Za-z0-9_:]+ \.\.\. ok" "$log" | sed -E 's/^test ([A-Za-z0-9_:]+) .*/\1/' >> $tmp/ok
  awk '/^failures:$/{inlist=1; next} inlist && /^    [A-Za-z0-9_:]+$/{sub(/^    /,""); print; next} inlist && !/^    /{inlist=0}' "$log" >> $tmp/bad
done
sort -u $tmp/ok -o $tmp/ok; sort -u $tmp/bad -o $tmp/bad
for id in $ids; do
  o=$(grep -cE "(^|::)${id}_" $tmp/ok); b=$(grep -cE "(^|::)${id}_" $tmp/bad)
  echo "$id passed=$o failed=$b"
done
rm -rf $tmp
