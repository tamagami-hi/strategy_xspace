EXITS = {
    "stop_loss": "stop loss",
    "target": "target",
    "trail": "trailing stop",
    "time_exit": "exit time",
    "overall_sl": "overall stop loss",
    "re_entry": "re-entry",
    "expiry": "expiry",
    "signal": "exit condition",
    "entry_cancelled": "entry cancelled",
}
QUARTERS = {
    "0-25": "lowest quarter",
    "25-50": "second quarter",
    "50-75": "third quarter",
    "75-100": "highest quarter",
}
BUCKETS = {
    "vix_percentile": QUARTERS,
    "iv_minus_realised": QUARTERS,
    "gap_size": {"small": "small", "mid": "middling", "large": "large"},
    "day_shape": {
        "range": "stayed in a range",
        "mixed": "in between",
        "trend": "trended",
    },
    "event_day": {"event": "event day", "none": "no event"},
    "tercile": {"low": "calm", "mid": "middle", "high": "wild"},
    "dte": {"0": "expiry day", "1": "day before expiry"},
}
NOUNS = {"positions": "trade", "legs": "leg"}


def exit_words(code: str) -> str:
    return EXITS.get(code, code.replace("_", " "))


def bucket_words(breakdown: str | None, bucket: str) -> str:
    if breakdown == "exit_reason":
        return exit_words(bucket)
    return BUCKETS.get(breakdown, {}).get(bucket, bucket)


def noun_of(counted: str) -> str:
    return NOUNS.get(counted, counted)


def counted_words(count: int, counted: str) -> str:
    noun = noun_of(counted)
    return f"{count:,} {noun}" if count == 1 else f"{count:,} {noun}s"


def days_words(count: int) -> str:
    return f"{count:,} day" if count == 1 else f"{count:,} days"
