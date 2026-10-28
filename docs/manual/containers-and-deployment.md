# Containers and deployment

Everything needed to put StrategySpace on `beonedge` behind `strategyspace.beonedge.in`. The release pipeline itself is in [release_manager/README.md](../../release_manager/README.md); this page is the one-time setup around it, adapted from env_home's `docs/manual/deployment.md`, which did the same for the broker login service. **Step 0 is done** (2026-10-28, provisioned the same evening); steps 1 to 3 are not.

## The box (verified 2026-10-28)

| Fact | Value |
| --- | --- |
| SSH | `ssh beonedge` (Tailscale, user `beonedge`, in the `docker` group, no passwordless sudo) |
| Size | 8 cores, 14.9 GiB RAM, 3 GiB swap |
| Disks | `/srv/dev_stack` SSD (434 G free); `/srv/data` HDD (the archive, 1.7 T free); `/srv/backup` HDD (1.7 T free, read 98–193 MB/s) |
| Edge | tunnel **beus**, `cloudflared` as a systemd service, **locally managed**: routes live in `/home/beonedge/.cloudflared/config.yml`. Every hostname goes to the host nginx on `localhost:80`, which routes by name |
| Neighbours | `boe-*`, `market-data-*` (tickvault), `cbl-*` (broker login, 47440), `aie-*`; ports 47410–47434 and 47440 taken. This stack uses **47450** |
| Deploy root | `/srv/dev_stack/STRATEGY_SPACE` (`beonedge`, 750, provisioned) |
| Backup root | `/srv/backup/STRATEGY_SPACE` (`beonedge`, 750, provisioned) |
| Archive | `/srv/data/DATA_DOWNLOADER/ARCHIVE`, uid 10001, files mode 0600 |
| Replay store | `/srv/backup/market_data_cache` (uid 10001, 750, empty) |

## Step 0: the three directories (once, needs your sudo password; done 2026-10-28)

```bash
ssh -t beonedge sudo install -d -o beonedge -g beonedge -m 750 /srv/dev_stack/STRATEGY_SPACE /srv/backup/STRATEGY_SPACE
ssh -t beonedge sudo install -d -o 10001 -g 10001 -m 750 /srv/backup/market_data_cache
```

The replay store belongs to uid 10001 because the app runs as that uid to read tickvault's archive (SRC-4). Then `./release_manager/status.sh --do provision` and `--diagnose`: it should report only the missing `.env`.

## Step 1: the subdomain and the tunnel (DEP-2)

The route follows every other `beonedge.in` site: tunnel → host nginx on `:80` → the app on `127.0.0.1:47450`. Both files are in [`release_manager/stacks/strategy_space/edge/`](../../release_manager/stacks/strategy_space/edge/).

**1. The tunnel rule** (no sudo; the file belongs to `beonedge`). Back up `~/.cloudflared/config.yml`, add the rule from `cloudflared-ingress.yml` **above** the final `- service: http_status:404`, and check it:

```bash
ssh beonedge 'cp ~/.cloudflared/config.yml ~/.cloudflared/config.yml.bak-$(date +%Y%m%d-%H%M%S)'
ssh beonedge 'cloudflared tunnel ingress validate && cloudflared tunnel ingress rule https://strategyspace.beonedge.in'
```

**2. The DNS record** (no sudo; uses the tunnel's `cert.pem`). It creates the proxied CNAME to the tunnel. Check the reply names `strategyspace.beonedge.in` exactly, not the name with another zone appended:

```bash
ssh beonedge 'cloudflared tunnel route dns beus strategyspace.beonedge.in'
```

**3. The nginx site** (your sudo). It admits only `127.0.0.1` and `::1`, so nothing but cloudflared reaches the app through nginx:

```bash
scp release_manager/stacks/strategy_space/edge/nginx-strategy-space.conf beonedge:/tmp/nginx-strategy-space.conf
ssh -t beonedge 'sudo install -m 644 /tmp/nginx-strategy-space.conf /etc/nginx/sites-available/strategy-space && sudo ln -sfn /etc/nginx/sites-available/strategy-space /etc/nginx/sites-enabled/strategy-space && sudo nginx -t && sudo systemctl reload nginx'
```

**4. Load the tunnel rule** (your sudo). A locally managed tunnel reads its config only at start, so this restarts it, and **every `beonedge.in` site drops for a few seconds**. Never during market hours: tickvault and the broker login depend on the box being reachable.

```bash
ssh -t beonedge 'sudo systemctl restart cloudflared && systemctl is-active cloudflared'
```

Until the app is deployed, `https://strategyspace.beonedge.in` answers 502 from nginx. **Create the Access application (step 2) before the first deploy.** Never publish 47450 any other way.

## Step 2: Cloudflare Access (DEP-3)

Google is already an identity provider on this Cloudflare account (env_home's deployment manual, step 2), and the reusable policy **only me** already exists.

Zero Trust → Access controls → Applications → **Create new application → Self-hosted and private**:

| App | Destination | Policy | Sign-in |
| --- | --- | --- | --- |
| `strategy-space` | `strategyspace.beonedge.in`, whole host | **only me** | Google only, instant authentication on, 24 h session |

Its Overview page shows the *Application Audience (AUD) Tag*: that is `SSP_ACCESS_AUD`, and `SSP_ACCESS_TEAM_DOMAIN` is `https://<team>.cloudflareaccess.com`. Check from outside that `/` and `/health` redirect to the Access login.

## Step 3: `.env` and the first deploy

1. Write `/srv/dev_stack/STRATEGY_SPACE/strategy_space/.env` from `.env.example` (Provision stages it beside it), then `chmod 600` it.
2. `./release_manager/status.sh --do export`, then `--do deploy` (or the menu), once phase 5 has an image.

## Hardening (when the app exists)

- **Security → Bots:** Bot Fight Mode on. Access already keeps everything else out.
- **SSL/TLS:** Full. The tunnel carries TLS to Cloudflare, so there is no origin certificate.
