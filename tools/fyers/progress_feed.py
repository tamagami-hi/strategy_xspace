import json
import threading
import time
from collections.abc import Callable
from datetime import datetime

from tools.fyers.ist import IST

QUIET_SECONDS = 15.0
LEAST_GAP_SECONDS = 1.0
STILL_READING = b": still reading\n\n"
END = b"event: end\ndata: stopped\n\n"


class Feed:
    def __init__(self, build: Callable[[datetime], dict]) -> None:
        self.build = build
        self.reading = threading.Lock()
        self.changed = threading.Condition()
        self.latest = b""
        self.number = 0
        self.watchers = 0
        self.stopped = threading.Event()

    def read(self) -> bytes:
        with self.reading:
            body = json.dumps(self.build(datetime.now(IST))).encode("utf-8")
        with self.changed:
            self.latest, self.number = body, self.number + 1
            self.changed.notify_all()
        return body

    def run(self) -> None:
        while not self.stopped.is_set():
            with self.changed:
                self.changed.wait_for(lambda: self.watchers or self.stopped.is_set())
            if self.stopped.is_set():
                return
            started = time.monotonic()
            self.read()
            self.stopped.wait(LEAST_GAP_SECONDS - (time.monotonic() - started))

    def stop(self) -> None:
        self.stopped.set()
        with self.changed:
            self.changed.notify_all()

    def drained(self, timeout: float) -> bool:
        with self.changed:
            return self.changed.wait_for(lambda: self.watchers == 0, timeout)

    def watch(self, send: Callable[[bytes], None]) -> None:
        with self.changed:
            self.watchers += 1
            self.changed.notify_all()
        seen = 0
        try:
            while True:
                with self.changed:
                    self.changed.wait_for(
                        lambda seen=seen: self.number != seen or self.stopped.is_set(),
                        QUIET_SECONDS,
                    )
                    number, body = self.number, self.latest
                if self.stopped.is_set():
                    send(END)
                    return
                if number == seen:
                    send(STILL_READING)
                    continue
                seen = number
                send(b"data: " + body + b"\n\n")
        finally:
            with self.changed:
                self.watchers -= 1
                self.changed.notify_all()
