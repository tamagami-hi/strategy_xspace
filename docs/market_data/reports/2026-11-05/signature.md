# The signature plot on the archive, 2026-11-05

**Written by the `engine` track on 2026-11-05 from one run on `beonedge` at 11:38 IST, during the session, which PRJ-10 allows: tickvault only saves data, and this reads finished files.** It measures how much noise sampling each index's spot every second carries ([analytics-plan](../../../engine/next/analytics-plan.md) §6). The raw output is [signature.json](signature.json). It covers every usable day of the archive, 44 sessions per index, not a long history.

## What the plot says

**The 1-second figure is not a clean measure of how much an index moved.** Two things happen, at two time scales, and they pull in opposite directions.

- **In the first few seconds the line falls, which is what noise looks like.** Some of a 1-second move reverses within seconds. From the 1-second point to its lowest, at 2 to 10 seconds, the line falls 27% on BANKNIFTY, 24% on FINNIFTY, 15% on NIFTY, 12% on BANKEX, 6% on SENSEX and 4% on MIDCPNIFTY. Read those as the rough share of 1-second variance that is noise. It is probably a little more, because the second effect is already pulling the other way by then.
- **After about 10 seconds the line rises, on all six, which is the opposite of noise.** Moves over minutes are larger than the seconds inside them add up to, so a second's move tends to carry on rather than reverse. By 300 seconds NIFTY reads 12% above its 1-second point, SENSEX 21% and MIDCPNIFTY 36%. Stale or smoothed values would look like this, since an index is computed from its constituents' last prices rather than traded, but this run measures the shape and cannot say why.
- **So the two can hide each other.** BANKNIFTY and FINNIFTY show mostly the noise: BANKNIFTY sits between 0.73 and 0.79 of its 1-second point from 5 to 1,800 seconds, so its 1-second figure reads about 30% above that level. MIDCPNIFTY shows almost only the rise. NIFTY, SENSEX and BANKEX show both, and cross their 1-second level near 30, 15 and 300 seconds.

**What follows.** `realised_var_1s` in the S table reads high on some indices and low on others, by different amounts, so it is a fair measure of one index against its own past and a poor one across indices. From 120 to 900 seconds the lines are steadiest: each moves about 6% of its 1-second point or less, but MIDCPNIFTY moves 11%. This changes nothing in the code. Whether `realised_var_1s` should give way to a longer interval is a choice for later, and the risk reference's Δ reads from this plot.

## The numbers

Each cell is the mean realised variance at that interval over the mean at 1 second, 44 days to each point.

| Interval | NIFTY | BANKNIFTY | FINNIFTY | MIDCPNIFTY | SENSEX | BANKEX |
| --- | --- | --- | --- | --- | --- | --- |
| 1 s | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 | 1.000 |
| 2 s | 0.878 | 0.826 | 0.830 | 0.960 | 0.963 | 0.952 |
| 5 s | 0.854 | 0.729 | 0.757 | 0.991 | 0.941 | 0.899 |
| 10 s | 0.913 | 0.727 | 0.778 | 1.054 | 0.967 | 0.881 |
| 15 s | 0.964 | 0.742 | 0.807 | 1.107 | 1.001 | 0.888 |
| 30 s | 1.032 | 0.757 | 0.843 | 1.183 | 1.069 | 0.921 |
| 60 s | 1.078 | 0.763 | 0.867 | 1.248 | 1.143 | 0.963 |
| 120 s | 1.101 | 0.766 | 0.881 | 1.303 | 1.182 | 0.994 |
| 300 s | 1.122 | 0.762 | 0.880 | 1.358 | 1.208 | 1.015 |
| 600 s | 1.139 | 0.768 | 0.881 | 1.407 | 1.228 | 1.033 |
| 900 s | 1.152 | 0.769 | 0.880 | 1.414 | 1.240 | 1.037 |
| 1,800 s | 1.215 | 0.793 | 0.905 | 1.467 | 1.305 | 1.065 |
| Mean 1-second realised variance | 3.753e-05 | 7.278e-05 | 6.622e-05 | 5.498e-05 | 3.617e-05 | 5.804e-05 |
| Days left out, all schema 1 | 28 | 28 | 28 | 16 | 28 | 16 |

- **The days:** 2026-09-01 to 2026-11-04, 44 sessions for each index. Every point of an index averages the same 44 days. The 28 schema-1 days from 2026-07-23 (16 from 2026-08-10 for BANKEX and MIDCPNIFTY) stay out (SRC-7).
- **The seconds:** 1,014,805 one-second returns per index, 23,064 a day of the session's 23,100, the same count on all six. Whole returns fall from that to 835,311 at 1,800 seconds, so no point is thin.

## How far to trust it

- **It is nine weeks of one market.** Nothing here says the shape holds in another period.
- **Long intervals are noisy.** A point's standard error against the 1-second point is about 0.9% at 60 s, 2% at 300 s, 3.4% at 900 s and 4.9% at 1,800 s, from √(4k/3n)/√44 with n = 23,064. That formula assumes steady variance, so treat it as a floor. The last step on every line, 900 to 1,800 seconds, is within two standard errors, so it should not be read as a further rise.
- **The window is the seed rows'.** The session runs 09:15 to 15:40 from `market_sessions`, whose rows are unverified. If the spot stops moving after the cash close, those seconds add zero at every interval, so the choice of window does not tilt the line.
- **A gap cannot tilt the line.** A second not captured or an unknown spot breaks the returns across it, and the same seconds stand behind every interval.

## The form

The form is [analytics-plan](../../../engine/next/analytics-plan.md) §6's, and `form` in the JSON says it in words. It replaced the first one in `369f256`, after the review found it could fake a slope. On a noiseless series with variance ×3 at the open and ×2 at the close over 400 days, the line stays within 5% of the 1-second point from 60 to 1,800 seconds (`a_noiseless_series_with_unequal_open_and_close_variance_stays_flat`). The first form read 0.934 at 1,800 seconds on that test.

## The run

- **Image:** `ssp-app:signature-369f256`, built with `docker/app.Dockerfile` from a clean tree at `main` `369f256`, shipped with `docker save | gzip -1 | ssh beonedge 'gunzip | docker load'`, and removed from both machines afterwards. `beonedge` held no `ssp-*` image or `ssp-check` container before or after.
- **Machine:** `beonedge`, Intel Core i7-7700 at 3.60 GHz, 8 cores, at one capped CPU.
- **Admin rows:** B3's seeds of `migrations/0002_seed_costs.sql` (sha256 `4e259e779ee6…`), every row unverified. Only `market_sessions` is read, and the file holds no risk-free rate.
- **Locks:** tally's `beonedge` lock and `flock` on `.temp/tracks/beonedge.lock` over the load, the run and the removal.
- **Result:** exit 0, 148.1 s wall, 147.2 s inside the check, peak 30.0 MiB of the 512 MiB limit.

```bash
docker run --rm --pull never --user 10001:10001 --network none --read-only --tmpfs /tmp --cap-drop ALL \
  --security-opt no-new-privileges:true -i --name ssp-check-signature --cpus 1 --memory 512m \
  -v /srv/data/DATA_DOWNLOADER/ARCHIVE:/data/archive:ro --entrypoint /bin/sh ssp-app:signature-369f256 \
  -c 'cat > /tmp/admin-rows.json && exec ssp-app check signature --archive /data/archive --admin /tmp/admin-rows.json' \
  < admin-rows.json > signature.json
```
