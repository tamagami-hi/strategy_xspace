import itertools
from decimal import Decimal

import numpy as np
from skfolio.model_selection import CombinatorialPurgedCV, WalkForward

from seeded import SplitMix64

DRAW_SEED = 12345
PUBLISHED_SEED = 1234567
PUBLISHED_STREAM = [
    6457827717110365317,
    3203168211198807973,
    9817491932198370423,
    4593380528125082431,
    16408922859458223821,
]


def stream_values():
    seeded = SplitMix64(PUBLISHED_SEED)
    stream = [seeded.next() for _ in PUBLISHED_STREAM]
    assert stream == PUBLISHED_STREAM, "SplitMix64 differs from the published stream"
    bounded = SplitMix64(DRAW_SEED)
    return {
        "published_seed": PUBLISHED_SEED,
        "published_stream": [str(value) for value in PUBLISHED_STREAM],
        "below_seed": DRAW_SEED,
        "below": [
            [bound, bounded.below(bound)] for bound in (1, 2, 3, 7, 10, 1000, 1 << 40)
        ],
    }


def expansions():
    cases = [
        ("15", "40", "5"),
        ("0.1", "0.7", "0.2"),
        ("0.05", "0.3", "0.05"),
        ("-1.5", "1.5", "0.75"),
        ("1", "2", "0.3"),
        ("100", "100", "7"),
        ("2.50", "3.00", "0.25"),
        ("0.001", "0.0035", "0.0005"),
    ]
    found = []
    for start, end, step in cases:
        value, values = Decimal(start), []
        while value <= Decimal(end):
            normal = value.normalize()
            values.append("0" if normal.is_zero() else format(normal, "f"))
            value += Decimal(step)
        found.append({"from": start, "to": end, "step": step, "values": values})
    return found


def draw(declared, samples, seed):
    seeded = SplitMix64(seed)
    drawn, seen = [], set()
    while len(drawn) < samples:
        picks = tuple(seeded.below(len(values)) for _, values in declared)
        if picks not in seen:
            seen.add(picks)
            drawn.append(
                {name: values[pick] for (name, values), pick in zip(declared, picks)}
            )
    return drawn


def grid_values():
    declared = [
        ("entry", ["09:20:00", "09:30:00", "09:45:00"]),
        ("sl_pct", ["15", "20", "25", "30"]),
        ("target", ["1.5", "2"]),
    ]
    grid = [
        dict(zip([name for name, _ in declared], chosen))
        for chosen in itertools.product(*[values for _, values in declared])
    ]
    return {
        "declared": [{"name": name, "values": values} for name, values in declared],
        "grid": grid,
        "draw_seed": DRAW_SEED,
        "draw_samples": 7,
        "draw": draw(declared, 7, DRAW_SEED),
    }


def walk_forward_values(days):
    cases = []
    for train, test, purged, anchored in [
        (30, 10, 3, True),
        (30, 10, 3, False),
        (20, 15, 0, False),
    ]:
        splitter = WalkForward(
            test_size=test, train_size=train, purged_size=purged, expand_train=anchored
        )
        windows = [
            {
                "in_sample": [int(train_index[0]), int(train_index[-1]) + 1],
                "out_of_sample": [int(test_index[0]), int(test_index[-1]) + 1],
            }
            for train_index, test_index in splitter.split(np.zeros((days, 1)))
        ]
        cases.append(
            {
                "in_sample": train,
                "out_of_sample": test,
                "embargo": purged,
                "anchored": anchored,
                "windows": windows,
            }
        )
    return {"reference": "skfolio WalkForward", "days": days, "cases": cases}


def cpcv_values(days):
    cases = []
    for folds, tests, purged, embargo in [(6, 2, 2, 1), (10, 2, 0, 0), (6, 3, 1, 2)]:
        splitter = CombinatorialPurgedCV(
            n_folds=folds, n_test_folds=tests, purged_size=purged, embargo_size=embargo
        )
        splits = []
        for train_index, test_lists in splitter.split(np.zeros((days, 1))):
            splits.append(
                {
                    "train": [int(day) for day in train_index],
                    "test": [[int(day) for day in fold] for fold in test_lists],
                }
            )
        cases.append(
            {
                "groups": folds,
                "test_groups": tests,
                "holding": purged,
                "embargo": purged + embargo,
                "splits_count": int(splitter.n_splits),
                "paths_count": int(splitter.n_test_paths),
                "path_ids": [
                    [int(path) for path in row] for row in splitter.get_path_ids()
                ],
                "splits": splits,
            }
        )
    return {"reference": "skfolio CombinatorialPurgedCV", "days": days, "cases": cases}
