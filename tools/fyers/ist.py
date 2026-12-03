from datetime import date, datetime, time, timedelta, timezone

IST = timezone(timedelta(hours=5, minutes=30), "IST")
SESSION_OPEN = time(9, 15)
SESSION_CLOSE = time(15, 30)
TOKEN_EXPIRY = time(6, 30)
MINUTE = 60


def day_start(day: date) -> int:
    return int(datetime.combine(day, time(0, 0), IST).timestamp())


def day_end(day: date) -> int:
    return day_start(day + timedelta(days=1)) - 1


def ist_day(epoch: int) -> date:
    return datetime.fromtimestamp(epoch, IST).date()


def clock_text(epoch: int) -> str:
    return datetime.fromtimestamp(epoch, IST).strftime("%H:%M")


def days(start: date, end: date) -> list[date]:
    return [start + timedelta(days=n) for n in range((end - start).days + 1)]


def windows(start: date, end: date, span: int) -> list[tuple[date, date]]:
    firsts = days(start, end)[::span]
    return [(first, min(first + timedelta(days=span - 1), end)) for first in firsts]


def session_minutes(day: date) -> list[int]:
    first = int(datetime.combine(day, SESSION_OPEN, IST).timestamp())
    close = int(datetime.combine(day, SESSION_CLOSE, IST).timestamp())
    return list(range(first, close, MINUTE))


def token_expiry(issued: datetime) -> datetime:
    local = issued.astimezone(IST)
    same_day = datetime.combine(local.date(), TOKEN_EXPIRY, IST)
    return same_day if local < same_day else same_day + timedelta(days=1)


def seconds_of_day(moment: time) -> int:
    return moment.hour * 3600 + moment.minute * 60


OFFSET_SECONDS = 5 * 3600 + 30 * 60
DAY_SECONDS = 86400


def in_session(epoch: int) -> bool:
    second = (epoch + OFFSET_SECONDS) % DAY_SECONDS
    return seconds_of_day(SESSION_OPEN) <= second < seconds_of_day(SESSION_CLOSE)
