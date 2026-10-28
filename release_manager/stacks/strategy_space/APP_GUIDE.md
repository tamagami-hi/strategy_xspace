# strategy_space on the VPS

This guide is shipped with every release into `/srv/dev_stack/STRATEGY_SPACE/strategy_space`. Everything below works with nothing but SSH.

```bash
ssh beonedge
cd /srv/dev_stack/STRATEGY_SPACE/strategy_space
```

## What runs

| Container | Image | Reachable from |
| --- | --- | --- |
| `ssp-app` | `ssp-app:<version>` (shipped) | `127.0.0.1:47450` on the host; cloudflared → host nginx (`edge/`) → here |

| Mount in `ssp-app` | Host path | Access |
| --- | --- | --- |
| `/data/archive` | `/srv/data/DATA_DOWNLOADER/ARCHIVE` (tickvault's) | read-only |
| `/data/cache` | `/srv/backup/market_data_cache` (the replay store) | read-write, uid 10001 |
| `/app/data` | volume `ssp_app_data` | read-write |

The container runs as uid 10001, the uid tickvault writes the archive with (mode 0600). The `beonedge` user can list the archive but cannot read its files; that is expected.

## Everyday commands

```bash
./strategy_space_deploy.sh                 # deploy the staged release (asks first)
./strategy_space_deploy.sh --reload        # recreate the container after editing .env
./strategy_space_rollback.sh --list        # releases available to roll back to
./strategy_space_rollback.sh               # back to the newest archived release
./strategy_space_rollback.sh --to <ver>    # back to a specific release
cat app-version.json                       # what is live, and what was before it
docker logs --tail 100 ssp-app
curl -fsS http://127.0.0.1:47450/health
```

## The replay store

`/srv/backup/market_data_cache` holds what the app derives from the archive to replay it fast. It is a cache: every byte in it can be rebuilt from the archive, which is never modified. A rollback leaves it as it is, so its format stays readable by the release before.

To rebuild it from scratch, stop the app, empty the directory **as uid 10001**, and start the app again:

```bash
docker stop ssp-app
v="$(jq -r .version app-version.json)"
docker run --rm --user 10001:10001 --network none --entrypoint sh \
    -v /srv/backup/market_data_cache:/c "ssp-app:$v" -c 'rm -rf /c/* /c/.[!.]*'
docker start ssp-app
```

Never delete or chmod anything under `/srv/data/DATA_DOWNLOADER/ARCHIVE`: it belongs to tickvault.

## Sharing the box

The box also runs the `boe-*`, `market-data-*`, `cbl-*` and `aie-*` stacks, and `market-data-*` captures the session every trading day. `ssp-app` is capped at 4 cores and 4 GiB in the compose file so a backtest cannot starve that capture. Every docker command here is scoped to project `strategy_space`, container `ssp-app` and `ssp-*` images. Never prune globally, and never restart `cloudflared`.
