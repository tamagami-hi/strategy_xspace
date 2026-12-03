import json
import socket
import threading
from http.server import BaseHTTPRequestHandler, HTTPServer

import pytest
from tools.fyers.transport import NetworkError, send


class Fyers(BaseHTTPRequestHandler):
    def do_GET(self):
        if self.path.startswith("/agent"):
            self.send_response(200)
            self.end_headers()
            self.wfile.write((self.headers["User-Agent"] or "").encode())
            return
        status = 422 if "bad" in self.path else 200
        body = json.dumps(
            {
                "s": "ok" if status == 200 else "error",
                "auth": self.headers["Authorization"],
            }
        )
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(body.encode())

    def do_POST(self):
        length = int(self.headers["Content-Length"])
        echoed = self.rfile.read(length)
        self.send_response(200)
        self.end_headers()
        self.wfile.write(echoed)

    def log_message(self, *_):
        pass


@pytest.fixture
def server():
    httpd = HTTPServer(("127.0.0.1", 0), Fyers)
    thread = threading.Thread(target=httpd.serve_forever, daemon=True)
    thread.start()
    yield f"http://127.0.0.1:{httpd.server_address[1]}"
    httpd.shutdown()
    httpd.server_close()


def test_a_get_returns_status_and_text_with_the_header_sent(server):
    reply = send(
        "GET", f"{server}/data/history?symbol=x", {"Authorization": "a:b"}, None
    )
    assert reply.status == 200
    assert json.loads(reply.text) == {"s": "ok", "auth": "a:b"}


def test_an_error_status_still_returns_fyers_json(server):
    reply = send("GET", f"{server}/bad", {"Authorization": "a:b"}, None)
    assert reply.status == 422
    assert json.loads(reply.text)["s"] == "error"


def test_a_post_sends_its_body(server):
    reply = send(
        "POST",
        f"{server}/api/v3/validate-authcode",
        {"Content-Type": "application/json"},
        b'{"code": "x"}',
    )
    assert reply.text == '{"code": "x"}'


def test_every_request_names_its_own_client_not_pythons_default(server):
    agent = send("GET", f"{server}/agent", {}, None).text
    assert agent
    assert not agent.startswith("Python-urllib")


def test_an_unreachable_host_is_a_network_error_naming_only_the_path():
    with socket.socket() as probe:
        probe.bind(("127.0.0.1", 0))
        port = probe.getsockname()[1]
    with pytest.raises(NetworkError, match="/data/history") as failed:
        send("GET", f"http://127.0.0.1:{port}/data/history?symbol=SECRETLESS", {}, None)
    assert "symbol=" not in str(failed.value)
