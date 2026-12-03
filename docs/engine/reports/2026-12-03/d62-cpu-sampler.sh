#!/usr/bin/env bash
seconds="${1:-150}"
ssh -o BatchMode=yes beonedge "id=\$(docker inspect -f '{{.Id}}' ssp-test-app); f=/sys/fs/cgroup/system.slice/docker-\$id.scope/cpu.stat; end=\$((\$(date +%s)+$seconds)); while [ \$(date +%s) -lt \$end ]; do echo \$(date +%s.%N) \$(sed -n 1p \$f); sleep 0.25; done"
