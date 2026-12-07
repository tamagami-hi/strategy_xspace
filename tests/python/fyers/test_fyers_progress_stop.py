import threading
import time
import urllib.request

from test_fyers_progress import free_port, next_snapshot, serve, small_store, stage
from tools.fyers.progress_feed import END, Feed
from tools.fyers.progress_page import PAGE


def test_a_watcher_is_told_the_feed_ended_before_its_stream_closes():
    feed = Feed(lambda now: {"at": now.isoformat()})
    sent: list[bytes] = []
    watching = threading.Thread(target=feed.watch, args=(sent.append,))
    watching.start()
    feed.read()
    deadline = time.monotonic() + 5
    while not sent:
        assert time.monotonic() < deadline, "the first reading was never sent"
        time.sleep(0.01)
    feed.stop()
    watching.join(timeout=5)
    assert not watching.is_alive()
    assert sent[-1] == END
    assert feed.drained(1.0)


def test_drained_waits_for_watchers_and_gives_up_after_its_time():
    feed = Feed(lambda now: {})
    with feed.changed:
        feed.watchers = 1
    started = time.monotonic()
    assert not feed.drained(0.2)
    assert time.monotonic() - started >= 0.2
    with feed.changed:
        feed.watchers = 0
    assert feed.drained(0.2)


def test_an_open_page_hears_the_end_when_the_server_stops(tmp_path):
    out = small_store(tmp_path / "out")
    port = free_port()
    server = serve(out, port)
    try:
        assert server.stdout.readline().startswith(f"Serving http://127.0.0.1:{port}")
        stream = urllib.request.urlopen(f"http://127.0.0.1:{port}/events", timeout=30)
        assert stage(next_snapshot(stream), 1)["done"] == 1
        server.stdin.close()
        rest = stream.read()
        assert b"event: end\n" in rest
        assert server.wait(timeout=10) == 0
    finally:
        server.kill()


def test_the_page_stops_reconnecting_once_the_server_says_it_ended():
    assert 'feed.addEventListener("end"' in PAGE
    listener = PAGE.split('feed.addEventListener("end"', 1)[1].split("});", 1)[0]
    assert "feed.close()" in listener
    assert "progress.sh" in listener
