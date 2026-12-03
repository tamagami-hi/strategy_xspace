import sys
from datetime import date
from pathlib import Path

from fyers_world import at

TICKVAULT = Path.home() / "PROJECTS" / "market_data_dwndr" / "backend"
DAY = date(2026, 11, 24)
NINE_FIFTEEN = at(DAY, 9, 15)
STRIKES = (2_500_000, 2_510_000)


def tickvault():
    sys.path.insert(0, str(TICKVAULT))
    try:
        import numpy as np
        from app.bin_codec import layout, writer
    finally:
        sys.path.remove(str(TICKVAULT))
    return np, layout, writer


def archive_day(
    path: Path,
    seconds: list[tuple[int, int, int, int]],
    day: date = DAY,
    expiry: date = DAY,
) -> None:
    np, layout, writer = tickvault()
    out = bytearray(
        layout.frame_bytes(
            writer.encode_index_header(
                layout.IndexHeader(day.isoformat(), "NIFTY", expiry.isoformat(), 0.05)
            )
        )
    )
    for sequence, (second, spot, call, put) in enumerate(seconds):
        calls, puts = layout.RawBlock.zeros(2), layout.RawBlock.zeros(2)
        calls.columns["ltp"] = np.array([call, call + 500], dtype=np.int64)
        puts.columns["ltp"] = np.array([put, 0], dtype=np.int64)
        frame = layout.IndexFrame(
            second * 1000,
            sequence,
            spot,
            1234,
            calls,
            np.array(STRIKES, dtype=np.int64),
            puts,
        )
        out += layout.frame_bytes(writer.encode_index_frame(frame))
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(bytes(out))
