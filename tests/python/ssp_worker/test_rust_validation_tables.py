import pyarrow as pa
import pyarrow.parquet as pq
from conftest import RESULTS

from ssp_worker.inputs import CSCV, SCHEMA_KEY, SSP_SCHEMA, read_table

VIEW = "sweep/analysis/base/view"
CPCV = (("path", pa.int32()), ("sharpe", pa.float64()))


def test_the_cscv_table_rust_writes_reads_with_the_worker_s_own_reader(written):
    name = f"{VIEW}/cscv.parquet"
    table = read_table(RESULTS / name, CSCV)
    assert table.num_rows == 6
    assert table.to_pylist() == written[name]


def test_the_cpcv_table_rust_writes_carries_its_schema_and_its_paths(written):
    name = f"{VIEW}/cpcv.parquet"
    table = read_table(RESULTS / name, CPCV)
    file = pq.ParquetFile(RESULTS / name)
    assert file.metadata.metadata[SCHEMA_KEY.encode()] == str(SSP_SCHEMA).encode()
    assert table.num_rows == 3
    assert table.to_pylist() == written[name]
