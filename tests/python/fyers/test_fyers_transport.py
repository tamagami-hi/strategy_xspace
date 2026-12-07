import gzip
import json
import socket
import threading
from http.server import BaseHTTPRequestHandler, HTTPServer

import pytest
from tools.fyers.transport import NetworkError, send

PACKED = {"s": "ok", "candles": [[1621814400, 1.5, 2.5, 1.0, 2.0, 100]] * 50}


class Fyers(BaseHTTPRequestHandler):
    def packed(self, status, payload):
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.send_header("Content-Encoding", "gzip")
        self.send_header("Content-Length", str(len(payload)))
        self.end_headers()
        self.wfile.write(payload)

    def do_GET(self):
        if self.path.startswith("/encoding"):
            self.send_response(200)
            self.end_headers()
            self.wfile.write((self.headers["Accept-Encoding"] or "").encode())
            return
        if self.path.startswith("/short"):
            self.send_response(200)
            self.send_header("Content-Length", "1000")
            self.end_headers()
            self.wfile.write(b'{"s": "ok", "can')
            self.wfile.flush()
            self.close_connection = True
            return
        if self.path.startswith("/gzip-broken"):
            self.packed(200, b"not gzip at all")
            return
        if self.path.startswith("/gzip-refused"):
            body = json.dumps({"s": "error", "code": -50, "message": "no data"})
            self.packed(422, gzip.compress(body.encode()))
            return
        if self.path.startswith("/gzip"):
            self.packed(200, gzip.compress(json.dumps(PACKED).encode()))
            return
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


def test_every_request_asks_for_a_gzip_answer(server):
    assert send("GET", f"{server}/encoding", {}, None).text == "gzip"


def test_a_gzip_answer_is_returned_as_the_json_it_holds(server):
    reply = send("GET", f"{server}/gzip?symbol=x", {"Authorization": "a:b"}, None)
    assert reply.status == 200
    assert reply.text == json.dumps(PACKED)


def test_a_gzip_error_answer_is_returned_as_the_json_it_holds(server):
    reply = send("GET", f"{server}/gzip-refused", {}, None)
    assert reply.status == 422
    assert json.loads(reply.text) == {"s": "error", "code": -50, "message": "no data"}


def test_a_plain_answer_is_returned_as_it_came_though_gzip_was_asked(server):
    reply = send(
        "GET", f"{server}/data/history?symbol=x", {"Authorization": "a:b"}, None
    )
    assert reply.text == json.dumps({"s": "ok", "auth": "a:b"})


def test_a_gzip_answer_that_does_not_unpack_is_a_network_error_naming_the_path(server):
    with pytest.raises(NetworkError, match="/gzip-broken") as failed:
        send("GET", f"{server}/gzip-broken?symbol=SECRETLESS", {}, None)
    assert "symbol=" not in str(failed.value)


def test_an_answer_cut_short_is_a_network_error_asked_again(server):
    with pytest.raises(NetworkError, match="/short"):
        send("GET", f"{server}/short", {}, None)
