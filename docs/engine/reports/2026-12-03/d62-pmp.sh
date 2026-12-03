#!/usr/bin/env bash
pid="$1"; samples="${2:-60}"; out="$3"
: > "$out"
for i in $(seq "$samples"); do
  kill -0 "$pid" 2>/dev/null || break
  gdb -q -nx -p "$pid" -batch -ex "set pagination off" -ex "thread apply all bt 40" 2>/dev/null | grep -E '^#|^Thread' >> "$out"
  echo "=== sample $i" >> "$out"
done
