"""Design-stage estimate only, for analytics-plan section 7: a simulated short ATM
straddle, attributed over different step sizes. Not a real day and not a running
path: a real day's residual is measured on beonedge at the build."""

import numpy as np
from scipy.special import ndtr

SEC_PER_YEAR = 365 * 86400.0
LOT, K_STEP, TICK = 75, 50.0, 0.05
R = 0.0525
ENTRY, EXIT, CLOSE = 9.333, 15.25, 15.5  # hours IST
PATHS = 60
RNG = np.random.default_rng(20261105)


def b76(F, K, T, s, call):
    v = s * np.sqrt(T)
    d1 = (np.log(F / K) + 0.5 * v * v) / v
    d2 = d1 - v
    D = np.exp(-R * T)
    return (
        D * (F * ndtr(d1) - K * ndtr(d2))
        if call
        else D * (K * ndtr(-d2) - F * ndtr(-d1))
    )


def greeks(F, K, T, s, call):
    v = s * np.sqrt(T)
    d1 = (np.log(F / K) + 0.5 * v * v) / v
    d2 = d1 - v
    D = np.exp(-R * T)
    phi = np.exp(-0.5 * d1 * d1) / np.sqrt(2 * np.pi)
    delta = D * (ndtr(d1) if call else ndtr(d1) - 1)
    gamma = D * phi / (F * v)
    vega = D * F * phi * np.sqrt(T)
    theta_year = -D * F * phi * s / (2 * np.sqrt(T)) + R * b76(F, K, T, s, call)
    return delta, gamma, theta_year, vega


def implied(price, F, K, T, call, start):
    s = start.copy()
    for _ in range(12):
        diff = b76(F, K, T, s, call) - price
        v = np.maximum(greeks(F, K, T, s, call)[3], 1e-8)
        s = np.clip(s - diff / v, 1e-4, 5.0)
    good = np.abs(b76(F, K, T, s, call) - price) < 1e-4
    return np.where(good, s, np.nan)


def day(dte):
    n = int((EXIT - ENTRY) * 3600)
    sec = np.arange(n + 1)
    T = np.broadcast_to(
        (dte * 86400.0 + (CLOSE - ENTRY) * 3600 - sec)[:, None] / SEC_PER_YEAR,
        (n + 1, PATHS),
    )
    per_sec = 0.12 / np.sqrt(252 * 22500)
    F = 24000 * np.exp(np.cumsum(RNG.normal(0, per_sec, (n + 1, PATHS)), axis=0))
    ret = F / 24000 - 1
    ou = np.zeros((n + 1, PATHS))
    shock = RNG.normal(0, 2.2e-5, (n + 1, PATHS))
    for i in range(1, n + 1):
        ou[i] = ou[i - 1] * (1 - 1 / 3600) + shock[i]
    atm = 0.13 + (0.05 if dte == 0 else 0) - 0.5 * ret + ou
    K = np.round(F[0] / K_STEP) * K_STEP
    F_seen = F + RNG.normal(0, 0.3, F.shape)
    mids = {}
    for call in (True, False):
        skew = 0.0004 * (24000 - K) / 50 if not call else 0.0
        fair = b76(F, K, T, atm + skew, call)
        noisy = fair + RNG.normal(0, 0.10, fair.shape)
        mids[call] = np.maximum(np.round(noisy / (TICK / 2)) * (TICK / 2), TICK / 2)
    return sec, T, F_seen, K, mids, atm


def attribute(step, sec, T, F, K, mids, atm):
    grid = np.unique(np.r_[sec[::step], sec[-1]])
    parts = dict(delta=0.0, gamma=0.0, theta=0.0, vega=0.0, residual=0.0, unknown=0.0)
    for call, sign in ((True, -1), (False, -1)):
        m, f, t = mids[call][grid], F[grid], T[grid]
        iv = implied(m, f, K, t, call, atm[grid])
        parts["unknown"] += np.isnan(iv).mean() / 2
        ok = ~np.isnan(iv)
        last = iv[0].copy()
        last_i = np.zeros(iv.shape[1], dtype=int)
        cols = np.arange(iv.shape[1])
        d = g = th = ve = re = np.zeros(iv.shape[1])
        for i in range(1, len(grid)):
            step_ok = ok[i] & ok[last_i, cols]
            a = last_i
            F0, F1, T0, T1 = f[a, cols], f[i], t[a, cols], t[i]
            s0, s1 = iv[a, cols], iv[i]
            with np.errstate(invalid="ignore"):
                dl, gm, tt, vg = greeks(F0, K, T0, s0, call)
                dF, dT, ds = F1 - F0, T0 - T1, s1 - s0
                pd, pg, pt, pv = dl * dF, 0.5 * gm * dF**2, tt * dT, vg * ds
            dv = m[i] - m[a, cols]
            w = np.where(step_ok, 1.0, 0.0)
            pd, pg, pt, pv = (np.nan_to_num(x) * w for x in (pd, pg, pt, pv))
            d, g, th, ve = d + pd, g + pg, th + pt, ve + pv
            re = re + np.nan_to_num(dv) * w - (pd + pg + pt + pv)
            last_i = np.where(ok[i], i, last_i)
        q = sign * LOT
        for name, value in zip(
            ("delta", "gamma", "theta", "vega", "residual"), (d, g, th, ve, re)
        ):
            parts[name] = parts[name] + q * value
    return parts


for dte in (3, 1, 0):
    sec, T, F, K, mids, atm = day(dte)
    gross = sum(-LOT * (mids[c][-1] - mids[c][0]) for c in (True, False))
    print(
        f"\nDTE {dte}: {PATHS} simulated paths, one lot of {LOT}, rupees, mid to mid; mean |gross| {np.abs(gross).mean():.0f}"
    )
    print(
        f"{'step':>7} {'|delta|':>8} {'gamma':>8} {'theta':>8} {'|vega|':>8} {'|resid|':>8} {'resid/|gross|':>13} {'p95|resid|':>10} {'unk':>6}"
    )
    for step in (1, 5, 15, 60, 300, 1800, len(sec) - 1):
        p = attribute(step, sec, T, F, K, mids, atm)
        res = np.abs(p["residual"])
        print(
            f"{step:>7} {np.abs(p['delta']).mean():>8.0f} {p['gamma'].mean():>8.0f} {p['theta'].mean():>8.0f} "
            f"{np.abs(p['vega']).mean():>8.0f} {res.mean():>8.1f} {res.mean() / np.abs(gross).mean():>13.3f} "
            f"{np.percentile(res, 95):>10.1f} {p['unknown']:>6.3f}"
        )
