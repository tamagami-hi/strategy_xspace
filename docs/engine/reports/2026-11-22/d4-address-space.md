# The analysis child's address space on beonedge, 2026-11-22

**Written by the `product` track on 2026-11-22 (D4) from 28 runs on `beonedge` between 23:16 and 23:18 IST, a Sunday, with the market shut.** That day the base view's full analysis of the operator's 84-day NIFTY run (`01a2035a-3fed-76e6-b344-04732ceab90e`, 16 analyses) died 3 s in at its 2,048 MiB `RLIMIT_AS`, the worker's first job since its start, while two adjusted views of the same run completed. This measures why, and what D4's fix gives.

## How it was run

Each run is a fresh container named `ssp-d4-measure`, `--rm`, from the deployed image `ssp-worker:0.1.1-dev.852.g3bb63259c`, `--network none --read-only --user 10001:10001 --memory 1g --memory-swap 1g --cpus 1`. The failed job's `job.json`, its `view/` and the NIFTY market table are mounted read-only from the worker's data folder and copied into the container's own 64 MiB tmpfs at the paths `job.json` names, so nothing outside the container is written. Inside, the child runs as the supervisor starts it: `env -i`, `PYTHONHASHSEED=0`, the three `*_NUM_THREADS=1`, the job's folder as its working directory and its limits (2,048 MiB, 120 s of CPU), plus the variables named below. It prints `/proc/self/status`'s `VmPeak`, `VmHWM` and `Threads` once the report is written. Before each run the script checks `free -m` (it skips the run under 4 GiB available; 10,986 MiB was the least seen) and the clock (it skips 09:15 to 15:30 IST). The script is [measure.sh](measure.sh); the raw lines are [runs.txt](runs.txt).

```
ssh beonedge 'bash -s baseline 10' < measure.sh
ssh beonedge 'bash -s arena 3 MALLOC_ARENA_MAX=1' < measure.sh
ssh beonedge 'bash -s pool 3 ARROW_DEFAULT_MEMORY_POOL=system' < measure.sh
ssh beonedge 'bash -s pinned 12 MALLOC_ARENA_MAX=1 ARROW_DEFAULT_MEMORY_POOL=system' < measure.sh
```

## What it found

| environment | runs | completed | VmPeak | VmHWM |
| --- | --- | --- | --- | --- |
| the supervisor's, as deployed | 10 | 9; run 9 exited 3 (`MemoryError`) | 2,028.8 to 2,035.0 MiB | 313.0 to 314.7 MiB |
| with `MALLOC_ARENA_MAX=1` | 3 | 3 | 1,773.0 MiB | 312.8 to 313.8 MiB |
| with `ARROW_DEFAULT_MEMORY_POOL=system` | 3 | 3 | 1,067.7 to 1,068.9 MiB | 306.8 to 307.3 MiB |
| with both, as D4's supervisor sets them | 12 | 12 | 747.7 to 755.1 MiB | 305.8 to 308.3 MiB |

- **The memory used is about 310 MiB either way; the rest is reservation.** pyarrow's default memory pool on these wheels is mimalloc, which reserves about 1 GiB of address space at its first allocation (the system pool takes about 960 MiB off the peak), and glibc gives every thread that allocates an arena of its own, reserving 64 MiB each (one arena for all takes about 260 MiB off, about 320 MiB with the system pool, whose allocations then go through glibc too). Unpinned, the child sits 13 to 19 MiB under its limit, so one more reservation at the wrong moment kills it, and whether it comes depends on how the threads overlap.
- **Twelve of twelve completed with both pins**, each run a fresh process, as the failed job was; the peak is about 37% of the limit. Two analyses at once stay within the worker's 5 GiB (architecture §6) with room to spare, and the limit stays the operator's 2,048 MiB.
- **The same on `falcon`**, over a copy of the same inputs with the code that lands: unpinned 2,023.9 MiB (2 runs), both pins 743.3 to 749.9 MiB (3 runs), with the child reading its inputs on its own thread, run by the same steps outside a container. With the system pool a child past its limit first failed launching pyarrow's read thread rather than raising `MemoryError`; D4 reads the inputs single-threaded, so the limit is named again.
- An earlier set of 22 runs by the same track that evening, streaming the inputs in rather than mounting them, gave the same figures: unpinned 1 of 10 died, the others 2,028.9 to 2,030.0 MiB; both pins 12 of 12 at 747.9 to 749.0 MiB.
