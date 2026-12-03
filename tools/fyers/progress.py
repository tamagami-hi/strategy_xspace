import argparse
import json
import sys
import threading
from datetime import datetime
from http.server import BaseHTTPRequestHandler, HTTPServer
from pathlib import Path

from tools.fyers.ist import IST
from tools.fyers.progress_days import Progress
from tools.fyers.progress_page import PAGE

HOST = "127.0.0.1"
TAKEN = 1


def handler(progress: Progress) -> type[BaseHTTPRequestHandler]:
    class Handler(BaseHTTPRequestHandler):
        def do_GET(self) -> None:
            if self.path in ("/", "/index.html"):
                self.answer("text/html; charset=utf-8", PAGE.encode("utf-8"))
            elif self.path == "/progress.json":
                body = json.dumps(progress.snapshot(datetime.now(IST)))
                self.answer("application/json", body.encode("utf-8"))
            else:
                self.send_error(404)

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


def until_stdin_closes(server: HTTPServer) -> None:
    while sys.stdin.buffer.readline():
        pass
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
    try:
        server = HTTPServer(
            (HOST, options.listen), handler(Progress(Path(options.out)))
        )
    except OSError as error:
        print(
            f"port {options.listen} is taken on this machine ({error})", file=sys.stderr
        )
        return TAKEN
    print(f"Serving http://{HOST}:{options.listen}", flush=True)
    threading.Thread(target=until_stdin_closes, args=(server,), daemon=True).start()
    with server:
        server.serve_forever()
    return 0


if __name__ == "__main__":
    sys.exit(main())
