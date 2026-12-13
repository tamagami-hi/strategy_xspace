import bisect
from itertools import combinations

MOST_CANDIDATES = 12


def fits(position: dict, group: tuple[dict, ...]) -> bool:
    if min(leg["entry_ts"] for leg in group) != position["entry_ts"]:
        return False
    exits = [leg["exit_ts"] for leg in group]
    if position["exit_ts"] is None:
        if None not in exits:
            return False
    elif None in exits or max(exits) != position["exit_ts"]:
        return False
    if position["gross_pnl"] is None:
        return True
    grosses = [leg["gross_pnl"] for leg in group]
    return None not in grosses and sum(grosses) == position["gross_pnl"]


def inside(position: dict, leg: dict) -> bool:
    end = position["exit_ts"]
    if end is None:
        return True
    return leg["exit_ts"] is not None and leg["exit_ts"] <= end


def candidates(position: dict, legs: list, starts: list, free: list) -> list:
    found = []
    at = bisect.bisect_left(starts, position["entry_ts"])
    end = position["exit_ts"]
    while at < len(legs) and len(found) < MOST_CANDIDATES:
        leg = legs[at]
        if end is not None and leg["entry_ts"] > end:
            break
        if free[at] and inside(position, leg):
            found.append(at)
        at += 1
    return found


def matched(positions: list, legs: list) -> list:
    starts = [leg["entry_ts"] for leg in legs]
    free = [True] * len(legs)
    found = []
    for position in positions:
        places = candidates(position, legs, starts, free)
        groups = [
            group
            for group in combinations(places, position["legs"])
            if fits(position, tuple(legs[place] for place in group))
        ]
        if len(groups) != 1:
            found.append(None)
            continue
        for place in groups[0]:
            free[place] = False
        found.append(tuple(legs[place] for place in groups[0]))
    return found
