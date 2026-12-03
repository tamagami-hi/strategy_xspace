import json
import threading

from tools.fyers.files import write_json


def test_two_threads_writing_one_file_never_fail(tmp_path):
    target = tmp_path / "coverage" / "contract.json"
    failures = []

    def writer(n):
        try:
            for i in range(200):
                write_json(target, {"writer": n, "i": i})
        except OSError as error:
            failures.append(error)

    threads = [threading.Thread(target=writer, args=(n,)) for n in range(4)]
    for thread in threads:
        thread.start()
    for thread in threads:
        thread.join()
    assert failures == []
    assert json.loads(target.read_text())["i"] == 199
    assert sorted(p.name for p in target.parent.iterdir()) == ["contract.json"]
