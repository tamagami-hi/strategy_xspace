"""What two SPAN files and a day's bhavcopy hold: `span_contracts.py <earlier .spn> <later .spn> <earlier day's bhavcopy .zip>`."""

import collections
import csv
import io
import sys
import xml.etree.ElementTree as ET
import zipfile


def options(path):
    found = {}
    for _, el in ET.iterparse(path, events=("end",)):
        if el.tag == "oopPf":
            for series in el.findall("series"):
                for opt in series.findall("opt"):
                    key = (el.findtext("pfCode"), series.findtext("pe"), opt.findtext("k"), opt.findtext("o"))
                    found[key] = opt.findtext("p")
            el.clear()
    return found


earlier, later = options(sys.argv[1]), options(sys.argv[2])
new, gone = set(later) - set(earlier), set(earlier) - set(later)
both = set(earlier) & set(later)
print("options", len(earlier), len(later), "only in the later", len(new), "only in the earlier", len(gone))
print("the later's own, by underlying", collections.Counter(key[0] for key in new).most_common(4))
print("the same price", sum(earlier[key] == later[key] for key in both), "of", len(both))
archive = zipfile.ZipFile(sys.argv[3])
rows = [
    row
    for row in csv.DictReader(io.TextIOWrapper(archive.open(archive.namelist()[0])))
    if row["OptnTp"] in ("CE", "PE")
]
key = lambda row: (row["TckrSymb"], row["XpryDt"].replace("-", ""), row["StrkPric"], row["OptnTp"][0])
held = [row for row in rows if key(row) in later]
same = lambda column: sum(abs(float(later[key(row)]) - float(row[column])) < 0.005 for row in held)
print("the earlier day's bhavcopy options", len(rows), "held by the later file", len(held))
print("whose price in the later file is the settlement price", same("SttlmPric"), "or the close", same("ClsPric"))
