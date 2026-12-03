import type { LevelStepRow } from '../../api/types/replay'
import { type LevelBook, stepsOf } from '../levelBook'
import { walker } from './sorted'

const SIDE_KEY = 'book:side'
const BASE_KEY = 'book:base'
const MTM_KEY = 'book:mtm'
const OWN_ROLES: readonly string[] = ['mtm', 'base', 'stop', 'target', 'hybrid']
const ENTRY = /^entry:(\d+)$/

function inForce(steps: readonly LevelStepRow[]) {
  const step = walker(steps, (row) => row.ts)
  return (ts: number) => step(ts)?.value ?? null
}

function ownBase(book: LevelBook, side: number) {
  const sideAt = inForce(stepsOf(book, SIDE_KEY))
  const baseAt = inForce(stepsOf(book, BASE_KEY))
  return (ts: number) => {
    const open = sideAt(ts)
    const base = baseAt(ts)
    return open !== null && Math.round(open) === side ? base : null
  }
}

function ownSteps(book: LevelBook, key: string, side: number): LevelStepRow[] {
  const base = ownBase(book, side)
  const valueAt = inForce(stepsOf(book, key))
  const times = new Set([SIDE_KEY, BASE_KEY, key].flatMap((each) => stepsOf(book, each).map((row) => row.ts)))
  const rows: LevelStepRow[] = []
  let last: number | null = null
  for (const ts of [...times].toSorted((left, right) => left - right)) {
    const [from, value] = [base(ts), valueAt(ts)]
    const shown = from === null || value === null ? null : value - from
    if (shown !== last) {
      rows.push({ ts, key, value: shown })
      last = shown
    }
  }
  return rows
}

export function bookSides(book: LevelBook): number[] {
  if (!book.defs.some((def) => def.key === SIDE_KEY)) {
    return []
  }
  const entered = book.defs.flatMap((def) => {
    const found = ENTRY.exec(def.condition ?? '')
    return found === null ? [] : [Number(found[1])]
  })
  const held = stepsOf(book, SIDE_KEY).flatMap((row) => (row.value === null ? [] : [Math.round(row.value)]))
  return [...new Set([...entered, ...held])].toSorted((left, right) => left - right)
}

export function sideBook(book: LevelBook, side: number): LevelBook {
  const defs = book.defs.filter((def) => def.chart.type === 'strategy_mtm' && OWN_ROLES.includes(def.role))
  const base = ownBase(book, side)
  const mtm = book.lines[MTM_KEY] ?? []
  const values = book.seconds.map((ts, at) => {
    const [from, value] = [base(ts), mtm[at]]
    return from === null || value === null || value === undefined ? null : value - from
  })
  const steps = defs.filter((def) => def.key !== MTM_KEY).flatMap((def) => ownSteps(book, def.key, side))
  return { defs, seconds: book.seconds, lines: { [MTM_KEY]: values }, steps: steps.toSorted((left, right) => left.ts - right.ts), marks: [] }
}
