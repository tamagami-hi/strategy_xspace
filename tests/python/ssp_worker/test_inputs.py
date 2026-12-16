import datetime
import decimal
import json

import pyarrow as pa
import pyarrow.parquet as pq
import pytest
from conftest import RESULTS

from ssp_worker.inputs import (
    MARKET_SCHEMA,
    SSP_SCHEMA,
    VIEW_DAILY,
    VIEW_TRADES,
    InputRefused,
    read_json,
    read_table,
    read_view,
)

PARQUET = [
    "run/fills.parquet",
    "run/trades.parquet",
    "run/daily.parquet",
    "run/equity.parquet",
    "run/events.parquet",
    "run/analysis/base/view/daily.parquet",
    "run/analysis/base/view/trades.parquet",
    "run/analysis/base-margin/view/margin.parquet",
    "run/analysis/base-attribution/view/held_on.parquet",
    "market/daily/NIFTY.parquet",
]


def plain(value):
    if isinstance(value, datetime.date):
        return value.isoformat()
    if isinstance(value, decimal.Decimal):
        return str(value)
    if isinstance(value, list):
        return {key: label for key, label in value}
    return value


def rows(table: pa.Table) -> list[dict]:
    return [
        {name: plain(value) for name, value in row.items()} for row in table.to_pylist()
    ]


def test_the_view_reads_with_every_value_rust_wrote(written, folder):
    view = read_view(folder)
    record = dict(written["run/analysis/base/view/view.json"])
    assert record.pop("ssp_schema") == SSP_SCHEMA
    assert view.record == record
    assert rows(view.daily) == written["run/analysis/base/view/daily.parquet"]
    assert rows(view.trades) == written["run/analysis/base/view/trades.parquet"]
    assert [field.name for field in view.daily.schema] == [n for n, _ in VIEW_DAILY]
    assert [field.name for field in view.trades.schema] == [n for n, _ in VIEW_TRADES]


@pytest.mark.parametrize("name", PARQUET)
def test_every_file_rust_writes_reads_in_pyarrow_with_the_values_it_wrote(
    written, name
):
    file = pq.ParquetFile(RESULTS / name)
    version = MARKET_SCHEMA if name.startswith("market/") else SSP_SCHEMA
    assert file.metadata.metadata[b"ssp_schema"] == str(version).encode()
    assert rows(file.read()) == written[name]


def test_the_values_cover_what_ssp_core_writes_beyond_32_and_64_bits(written):
    fills = written["run/fills.parquet"]
    assert fills[0]["key"] == "OPT:NFO:NIFTY:2026-10-13:2455000:CE"
    assert fills[0]["leg"] == 65_535
    assert int(fills[0]["stt"]) > 2**63
    trades = written["run/trades.parquet"]
    assert trades[0]["exit_fill_id"] == 2**32 - 1
    assert int(trades[0]["net_pnl"]) < -(2**63)
    assert [fill["reason"] for fill in fills] == ["entry", "stop_loss", "expiry"]


@pytest.mark.parametrize("version", ["1", None])
def test_a_table_of_another_or_no_ssp_schema_is_refused_naming_it(folder, version):
    path = folder / "view" / "daily.parquet"
    table = pq.read_table(path)
    with pq.ParquetWriter(path, table.schema) as writer:
        if version is not None:
            writer.add_key_value_metadata({"ssp_schema": version})
        writer.write_table(table)
    with pytest.raises(InputRefused) as refused:
        read_table(path, VIEW_DAILY)
    message = str(refused.value)
    assert str(path) in message
    if version is None:
        assert "carries no ssp_schema" in message
    else:
        assert "is ssp_schema 1; this worker reads 2" in message


def test_a_table_whose_columns_differ_is_refused(folder):
    path = folder / "view" / "trades.parquet"
    table = pq.read_table(path)
    changed = table.set_column(
        table.schema.get_field_index("net_pnl"),
        "net_pnl",
        table.column("net_pnl").cast(pa.float64()),
    )
    with pq.ParquetWriter(path, changed.schema) as writer:
        writer.add_key_value_metadata({"ssp_schema": "2"})
        writer.write_table(changed)
    with pytest.raises(InputRefused, match="columns are not ssp_schema 2's"):
        read_table(path, VIEW_TRADES)
    dropped = table.drop_columns(["pct_slippage"])
    with pq.ParquetWriter(path, dropped.schema) as writer:
        writer.add_key_value_metadata({"ssp_schema": "2"})
        writer.write_table(dropped)
    with pytest.raises(InputRefused, match="columns are not ssp_schema 2's"):
        read_table(path, VIEW_TRADES)


@pytest.mark.parametrize("version", [1, "2", None])
def test_a_json_file_of_another_or_no_ssp_schema_is_refused(folder, version):
    path = folder / "view" / "view.json"
    record = json.loads(path.read_text())
    record.pop("ssp_schema")
    if version is not None:
        record["ssp_schema"] = version
    path.write_text(json.dumps(record))
    with pytest.raises(InputRefused) as refused:
        read_json(path)
    assert str(path) in str(refused.value)


def test_a_view_at_ssp_schema_1_is_refused_naming_its_version(folder):
    for name in ("daily", "trades"):
        path = folder / "view" / f"{name}.parquet"
        table = pq.read_table(path)
        pq.write_table(table.replace_schema_metadata({"ssp_schema": "1"}), path)
    path = folder / "view" / "view.json"
    path.write_text(json.dumps(json.loads(path.read_text()) | {"ssp_schema": 1}))
    with pytest.raises(InputRefused) as refused:
        read_view(folder)
    assert str(refused.value) == f"{path} is ssp_schema 1; this worker reads 2"
    path.write_text(json.dumps(json.loads(path.read_text()) | {"ssp_schema": 2}))
    with pytest.raises(InputRefused) as refused:
        read_view(folder)
    daily = folder / "view" / "daily.parquet"
    assert str(refused.value) == f"{daily} is ssp_schema 1; this worker reads 2"


def test_a_market_table_at_ssp_schema_1_is_read(written, folder):
    path = RESULTS / "market" / "daily" / "NIFTY.parquet"
    assert pq.ParquetFile(path).metadata.metadata[b"ssp_schema"] == b"1"
    view = read_view(folder, {"name": "NIFTY", "path": str(path)})
    assert view.underlying == "NIFTY"
    assert rows(view.market) == written["market/daily/NIFTY.parquet"]


def test_a_view_record_with_other_keys_is_refused(folder):
    path = folder / "view" / "view.json"
    record = json.loads(path.read_text())
    record["kept_trades"] = 6
    path.write_text(json.dumps(record))
    with pytest.raises(InputRefused, match="kept_trades"):
        read_view(folder)


@pytest.mark.parametrize("name", ["view.json", "daily.parquet", "trades.parquet"])
def test_a_missing_view_file_is_refused_naming_it(folder, name):
    (folder / "view" / name).unlink()
    with pytest.raises(InputRefused) as refused:
        read_view(folder)
    assert str(folder / "view" / name) in str(refused.value)
    assert "is missing" in str(refused.value)


def test_a_file_that_is_not_parquet_or_json_is_refused(folder):
    (folder / "view" / "daily.parquet").write_bytes(b"not parquet")
    with pytest.raises(InputRefused, match="daily.parquet"):
        read_view(folder)
    (folder / "view" / "view.json").write_text("[1, 2]")
    with pytest.raises(InputRefused, match="not a JSON object"):
        read_json(folder / "view" / "view.json")
