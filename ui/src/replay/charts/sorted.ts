export function lastAtOrBefore<Row>(rows: readonly Row[], ts: number, at: (row: Row) => number): Row | undefined {
  let low = 0
  let high = rows.length
  while (low < high) {
    const middle = (low + high) >>> 1
    if (at(rows[middle]) <= ts) {
      low = middle + 1
    } else {
      high = middle
    }
  }
  return low === 0 ? undefined : rows[low - 1]
}

export function walker<Row>(rows: readonly Row[], at: (row: Row) => number): (ts: number) => Row | undefined {
  let next = 0
  let found: Row | undefined
  return (ts) => {
    while (next < rows.length && at(rows[next]) <= ts) {
      found = rows[next]
      next += 1
    }
    return found
  }
}
