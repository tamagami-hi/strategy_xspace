#!/usr/bin/env bash
set -u
bin="$1"; tag="$2"; T=tmp
for s in onebook put; do
  out=$T/run63_${tag}_$s
  rm -rf $out && mkdir -p $out
  start=$(date +%s.%N)
  $T/$bin check run --archive $T/archive --registry $T/registry --admin $T/admin.json --strategy $s.json --from 2026-09-01 --to 2026-12-02 --out $out --data $T/data > $out.json 2> $out.err
  echo "$tag $s exit $? wall $(echo "$(date +%s.%N) - $start" | bc)"
done
