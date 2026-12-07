import argparse
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

from tools.fyers.progress_days import Progress
from tools.fyers.progress_feed import Feed
from tools.fyers.progress_page import PAGE

HOST = "127.0.0.1"
TAKEN = 1
GOODBYE_SECONDS = 2.0


class Server(ThreadingHTTPServer):
    block_on_close = False


def handler(feed: Feed) -> type[BaseHTTPRequestHandler]:
    class Handler(BaseHTTPRequestHandler):
        def do_GET(self) -> None:
            if self.path in ("/", "/index.html"):
                self.answer("text/html; charset=utf-8", PAGE.encode("utf-8"))
            elif self.path == "/progress.json":
                self.answer("application/json", feed.read())
            elif self.path == "/events":
                self.stream()
            else:
                self.send_error(404)

        def stream(self) -> None:
            self.send_response(200)
            self.send_header("Content-Type", "text/event-stream")
            self.send_header("Cache-Control", "no-store")
            self.end_headers()

            def send(chunk: bytes) -> None:
                self.wfile.write(chunk)
                self.wfile.flush()

            try:
                feed.watch(send)
            except (BrokenPipeError, ConnectionResetError):
                return

        def answer(self, kind: str, body: bytes) -> None:
            self.send_response(200)
            self.send_header("Content-Type", kind)
            self.send_header("Content-Length", str(len(body)))
            self.send_header("Cache-Control", "no-store")
            self.end_headers()
            self.wfile.write(body)

        def log_message(self, format: str, *args: object) -> None:
            return

    return Handler


def until_stdin_closes(server: Server, feed: Feed) -> None:
    while sys.stdin.buffer.readline():
        pass
    feed.stop()
    feed.drained(GOODBYE_SECONDS)
    server.shutdown()


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        prog="python3 -m tools.fyers.progress",
        description="A page of the FYERS download's progress on 127.0.0.1; it ends when stdin closes.",
    )
    parser.add_argument("--listen", type=int, required=True, metavar="PORT")
    parser.add_argument(
        "--out", required=True, help="FYERS_OUT: where _state and _coverage live"
    )
    options = parser.parse_args(argv)
    progress = Progress(Path(options.out))
    feed = Feed(progress.snapshot)
    try:
        server = Server((HOST, options.listen), handler(feed))
    except OSError as error:
        print(
            f"port {options.listen} is taken on this machine ({error})", file=sys.stderr
        )
        return TAKEN
    print(f"Serving http://{HOST}:{options.listen}", flush=True)
    threading.Thread(target=feed.run, daemon=True).start()
    threading.Thread(
        target=progress.storage.run,
        args=(lambda: feed.watchers > 0, feed.stopped),
        daemon=True,
    ).start()
    threading.Thread(
        target=until_stdin_closes, args=(server, feed), daemon=True
    ).start()
    with server:
        server.serve_forever()
    return 0


if __name__ == "__main__":
    sys.exit(main())
