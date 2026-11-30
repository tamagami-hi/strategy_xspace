import type { LevelDef, LevelMarkRow, LevelStepRow, ReplayLevels } from '../api/types/replay'

const SECOND_MS = 1_000

export interface LevelBook {
  defs: readonly LevelDef[]
  seconds: readonly number[]
  lines: Readonly<Record<string, readonly (number | null)[]>>
  steps: readonly LevelStepRow[]
  marks: readonly LevelMarkRow[]
}

export const EMPTY_BOOK: LevelBook = { defs: [], seconds: [], lines: {}, steps: [], marks: [] }

function secondsOf(event: ReplayLevels): number[] {
  if (event.from_ts === null) {
    return []
  }
  const seconds = [event.from_ts]
  for (const after of event.after) {
    seconds.push(seconds[seconds.length - 1] + after * SECOND_MS)
  }
  return seconds
}

function rowText(row: LevelStepRow | LevelMarkRow) {
  return JSON.stringify(row)
}

function addedOnce<Row extends LevelStepRow | LevelMarkRow>(held: readonly Row[], more: readonly Row[]): readonly Row[] {
  if (more.length === 0) {
    return held
  }
  const seen = new Set(held.filter((row) => row.ts >= more[0].ts).map(rowText))
  const fresh = more.filter((row) => !seen.has(rowText(row)))
  return fresh.length === 0 ? held : [...held, ...fresh]
}

export function cutBook(book: LevelBook, ts: number): LevelBook {
  const last = book.seconds.findLastIndex((second) => second <= ts)
  const ahead = (book.steps.at(-1)?.ts ?? -Infinity) > ts || (book.marks.at(-1)?.ts ?? -Infinity) > ts
  if (last === book.seconds.length - 1 && !ahead) {
    return book
  }
  const keep = last + 1
  const lines = Object.fromEntries(Object.entries(book.lines).map(([key, values]) => [key, values.slice(0, keep)]))
  return {
    defs: book.defs,
    seconds: book.seconds.slice(0, keep),
    lines,
    steps: book.steps.filter((step) => step.ts <= ts),
    marks: book.marks.filter((mark) => mark.ts <= ts),
  }
}

function linesOf(event: ReplayLevels, count: number): Record<string, (number | null)[]> {
  const spread = Object.entries(event.changes ?? {}).map(([key, pairs]) => {
    const values: (number | null)[] = Array.from({ length: count }, () => null)
    for (const [at, value] of pairs.filter(([at]) => at >= 0 && at < count)) {
      values[at] = value
    }
    return [key, values] as const
  })
  return { ...event.lines, ...Object.fromEntries(spread) }
}

function appended(book: LevelBook, event: ReplayLevels): LevelBook {
  const seconds = secondsOf(event)
  const given = linesOf(event, seconds.length)
  const held = book.seconds[book.seconds.length - 1] ?? -Infinity
  const skip = seconds.findIndex((second) => second > held)
  const from = skip < 0 ? seconds.length : skip
  const steps = addedOnce(book.steps, event.steps)
  const marks = addedOnce(book.marks, event.marks)
  if (from >= seconds.length && steps === book.steps && marks === book.marks) {
    return book
  }
  const keys = new Set([...Object.keys(book.lines), ...Object.keys(given)])
  const lines = Object.fromEntries(
    [...keys].map((key) => {
      const before = book.lines[key] ?? book.seconds.map(() => null)
      const more = (given[key] ?? seconds.map(() => null)).slice(from)
      return [key, more.length === 0 ? before : [...before, ...more]]
    }),
  )
  return {
    defs: book.defs,
    seconds: from >= seconds.length ? book.seconds : [...book.seconds, ...seconds.slice(from)],
    lines,
    steps,
    marks,
  }
}

export function addLevels(book: LevelBook, event: ReplayLevels): LevelBook {
  const cut = event.rewound_to_ts === undefined ? book : cutBook(book, event.rewound_to_ts)
  if (event.from_start) {
    return appended({ ...EMPTY_BOOK, defs: event.defs ?? cut.defs }, event)
  }
  return appended(cut, event)
}

export function lineOf(book: LevelBook, key: string): { ts: number; value: number }[] {
  const values = book.lines[key] ?? []
  return book.seconds.flatMap((ts, at) => {
    const value = values[at]
    return value === null || value === undefined ? [] : [{ ts, value }]
  })
}

export function stepsOf(book: LevelBook, key: string): LevelStepRow[] {
  return book.steps.filter((step) => step.key === key)
}

export function defOf(book: LevelBook, key: string): LevelDef | undefined {
  return book.defs.find((def) => def.key === key)
}
