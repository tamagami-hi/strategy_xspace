import json, sys
import pyarrow.parquet as pq
stack = json.load(open(sys.argv[1]))["fills"]
local = pq.read_table(sys.argv[2]).to_pylist()
side = {-1: "sell", 1: "buy"}
s = sorted((f["fill_id"], f["ts"], f["leg"], f["security_id"], f["side"], f["quantity"], f["fill_price_paise"], f["decision_ts"], f["reason"]) for f in stack)
l = sorted((f["fill_id"], f["ts"], f["leg"], f["security_id"], side[f["side"]], f["quantity"], f["fill_price"], f["decision_ts"], f["reason"]) for f in local)
print("stack", len(s), "local", len(l), "identical", s == l)
for a, b in zip(s, l):
    if a != b:
        print("first difference", a, b)
        break
