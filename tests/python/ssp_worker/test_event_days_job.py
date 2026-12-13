import json
from datetime import UTC, datetime

import psycopg
from conftest import owner_of, queue_analysis, set_limit
from test_supervisor import drive, ended, supervisor

ENTERED = datetime(2026, 10, 1, tzinfo=UTC)


def enter_calendar(url: str) -> None:
    with psycopg.connect(url, autocommit=True) as connection:
        admin = owner_of(connection)
        for day, kind in (("2026-10-13", "results"), ("2026-10-13", "policy")):
            connection.execute(
                "insert into market_events (date, kind, description, source, "
                "entered_by, entered_at) values (%s, %s, 'fixture', 'test', %s, %s)",
                (day, kind, admin, ENTERED),
            )
        connection.execute(
            "insert into market_event_spans (first_day, last_day, source, entered_by, "
            "entered_at) values ('2026-10-12', '2026-10-16', 'test', %s, %s)",
            (admin, ENTERED),
        )


def test_the_admin_s_calendar_reaches_the_job_and_splits_its_positions(
    database, tmp_path
):
    set_limit(database, 2)
    enter_calendar(database)
    data = tmp_path / "data"
    queued = queue_analysis(database, data)
    worker = supervisor(database, data)
    worker.prepare()
    drive(worker, ended(database, queued.job))
    job = json.loads((queued.folder / "job.json").read_text())
    assert job.get("events") == {
        "days": [
            {"date": "2026-10-13", "kind": "policy", "underlying": None},
            {"date": "2026-10-13", "kind": "results", "underlying": None},
        ],
        "spans": [{"first_day": "2026-10-12", "last_day": "2026-10-16"}],
    }
    report = json.loads((queued.folder / "report.json").read_text())
    found = report["items"]["events.event_day"]
    assert (found["value"], found["n"]) == (4, 6)
    assert found["params"]["unknown"].startswith("2 of 6 positions")
