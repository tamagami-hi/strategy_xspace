"""Fixture days added after A1, each in a root of its own; generate.py imports this.

archive/ never gains a file, so A2's golden registry and its tests keep their
meaning (security-id-plan section 3, "The golden registries"). Each day here is
written as archive_days.single_generation writes BANKNIFTY's: one
IndexBinWriter cycle of three frames.
"""

from __future__ import annotations

SENSEX_SPOT_BASE = 8_204_500


def sensex_10_29(kit):
    """BSE's Thursday weekly on its own expiry day (DTE 0), at ATM 82,000 (A3)."""
    root, day = "sensex", "2026-10-29"
    strikes = kit.axis_of(81_700, 7, 100)
    frames = [
        kit.Frame(
            kit.ist_ms(day, f"09:15:{k:02d}.600"),
            k,
            k + 1,
            strikes,
            spot_base=SENSEX_SPOT_BASE,
        )
        for k in range(3)
    ]
    folder = kit.raw / root / "INDICES/SENSEX"
    raw = kit.codec.v2_generations(
        folder / f"{day}.bin", (day, "SENSEX", day), [frames]
    )
    file = f"INDICES/SENSEX/{day}.bin.zst"
    built = kit.Built(
        root, file, raw, kit.header(2, day, "SENSEX", day), kit.entries(frames), 4
    )
    return [built], [
        {"root": root, "underlying": "SENSEX", "date": day, "segments": [file]}
    ]


def days(kit):
    """Every later root's files, and the days they make."""
    return sensex_10_29(kit)
