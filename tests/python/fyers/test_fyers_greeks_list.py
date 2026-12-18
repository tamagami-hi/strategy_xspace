import json

from fyers_wide import world
from test_fyers_cli import Run
from test_fyers_greeks_again import (
    AFTER_EXPIRY,
    LIVE,
    NULL,
    again,
    again_keys,
    asked,
    downloaded,
    fyers_now_serves,
)


def dry_run_saving(run, listed):
    run.now = AFTER_EXPIRY
    run.send = Run.no_network
    run.lines.clear()
    return run("greeks-again", "--dry-run", "--list", str(listed))


def test_the_dry_run_saves_each_request_it_counted(tmp_path):
    run = downloaded(tmp_path)
    listed = tmp_path / "greeks-again.json"

    assert dry_run_saving(run, listed) == 0

    saved = json.loads(listed.read_text())
    assert saved["saved_at"] == AFTER_EXPIRY.isoformat()
    assert sorted(r["symbol"] for r in saved["requests"]) == sorted([NULL, *LIVE])
    assert sum(r["live"] for r in saved["requests"]) == 2
    assert all(
        r["key"].startswith("1MIN/expired-greeks-again/") for r in saved["requests"]
    )
    assert f"The list is saved in {listed}." in run.text
    assert again_keys(run) == []


def test_the_real_run_asks_the_saved_list_and_walks_nothing_again(tmp_path):
    run = downloaded(tmp_path)
    listed = tmp_path / "greeks-again.json"
    assert dry_run_saving(run, listed) == 0
    saved = json.loads(listed.read_text())
    saved["requests"] = [r for r in saved["requests"] if r["symbol"] == NULL]
    listed.write_text(json.dumps(saved))
    wide = fyers_now_serves(*LIVE)

    assert again(run, wide, "--list", str(listed), now=AFTER_EXPIRY) == 0

    assert [q["symbol"] for q in asked(wide)] == [NULL]
    assert "Greeks asked again: 1 requests" in run.text
    assert f"From the list saved at {AFTER_EXPIRY.isoformat()}." in run.text


def test_a_request_answered_since_the_list_was_saved_is_not_asked_again(tmp_path):
    run = downloaded(tmp_path)
    listed = tmp_path / "greeks-again.json"
    assert dry_run_saving(run, listed) == 0
    assert (
        again(run, fyers_now_serves(*LIVE), "--list", str(listed), now=AFTER_EXPIRY)
        == 0
    )
    nothing = world()
    nothing.calls.clear()

    assert again(run, nothing, "--list", str(listed), now=AFTER_EXPIRY) == 0

    assert asked(nothing) == []
    assert "Done: 0 fetched, 3 kept from earlier runs" in run.text


def test_a_list_with_narrowing_options_or_one_not_saved_by_a_dry_run_is_refused(
    tmp_path,
):
    run = downloaded(tmp_path)
    listed = tmp_path / "greeks-again.json"
    assert dry_run_saving(run, listed) == 0

    assert again(run, world(), "--list", str(listed), "--underlying", "NIFTY") == 1
    assert "give --stage, --underlying, --from and --to to the dry run" in run.text
    assert again(run, world(), "--list", str(tmp_path / "missing.json")) == 1
    assert "missing.json: not a list greeks-again --dry-run saved" in run.text
    stranger = tmp_path / "stranger.json"
    stranger.write_text(
        json.dumps(
            {
                "saved_at": "x",
                "requests": [
                    {
                        "key": "1MIN/history/X",
                        "symbol": "X",
                        "start": 1,
                        "end": 2,
                        "live": False,
                    }
                ],
            }
        )
    )
    assert again(run, world(), "--list", str(stranger)) == 1
    assert "stranger.json: not a list greeks-again --dry-run saved" in run.text
