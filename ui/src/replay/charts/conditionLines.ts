import type { LevelDef, LevelMarkRow, LevelUnit } from '../../api/types/replay'
import { istSeconds } from '../../format/time'
import { type LevelBook, stepsOf } from '../levelBook'
import { lastAtOrBefore, walker } from './sorted'

const LINE_ROLES: readonly string[] = ['trailing_line', 'entry_line', 'line', 'level', 'rung']
const ROLE_WORDS: Record<string, string> = { trailing_line: 'trailing line', entry_line: 'entry line', line: 'line', level: 'level', rung: 'rung' }
const SCALES: Record<LevelUnit, number> = { paise: 0.01, number: 1, fraction: 100, bool: 1 }
const SIDE_EXIT = 'side_exit'
const PRICE = new Intl.NumberFormat('en-IN', { minimumFractionDigits: 2, maximumFractionDigits: 2 })

export interface LinePoint {
  ts: number
  value: number | null
  live: boolean
  rung?: number
}

export interface ConditionLine {
  key: string
  role: string
  label: string
  slot: number
  points: LinePoint[]
}

export interface ConditionMark {
  ts: number
  value: number
  spent: boolean
  text: string
}

export function isLine(def: LevelDef) {
  return LINE_ROLES.includes(def.role)
}

export function lineTitle(def: LevelDef) {
  return def.role === 'rung' ? def.label : `${ROLE_WORDS[def.role] ?? def.role} ${def.label}`
}

function chosenAt(book: LevelBook, def: LevelDef) {
  const step = walker(stepsOf(book, `${def.key}:chosen`), (row) => row.ts)
  return (ts: number) => step(ts)?.value ?? undefined
}

function partsOf(condition: string | null) {
  return (condition ?? '').split(':')
}

export function isBySide(defs: readonly LevelDef[]) {
  return defs.some((def) => partsOf(def.condition)[0] === SIDE_EXIT)
}

export function conditionName(condition: string | null, bySide = false) {
  const [kind, index] = partsOf(condition)
  const number = Number(index) + 1
  if (kind === SIDE_EXIT) {
    return `Side ${number} exit`
  }
  if (kind === 'exit') {
    return `Exit ${number}`
  }
  return bySide ? `Side ${number} entry` : `Entry, side ${number}`
}

function exitIndexOf(condition: string | null) {
  const [kind, first, second] = partsOf(condition)
  if (kind === 'exit') {
    return Number(first)
  }
  return kind === SIDE_EXIT ? Number(second) : null
}

function liveAt(book: LevelBook, def: LevelDef) {
  const step = walker(stepsOf(book, `${def.condition}:${def.part}:live`), (row) => row.ts)
  return (ts: number) => step(ts)?.value === 1
}

function pointsOf(book: LevelBook, def: LevelDef, position: number, startOf: (ts: number) => number): LinePoint[] {
  const values = book.lines[def.key] ?? []
  const scale = SCALES[def.unit]
  const live = liveAt(book, def)
  if (def.clock === 'constant') {
    const first = values.findIndex((value, at) => value !== null && book.seconds[at] <= position)
    const value = values[first]
    if (first < 0 || value === null || value === undefined) {
      return []
    }
    const ends = [...new Set([startOf(book.seconds[first]), startOf(position)])]
    return ends.map((ts) => ({ ts, value: value * scale, live: live(ts) }))
  }
  const byStart = new Map<number, LinePoint>()
  const chosen = chosenAt(book, def)
  const sparse = def.clock === 'bars' || def.clock === 'changes'
  book.seconds.forEach((ts, at) => {
    const value = values[at]
    if (ts > position || (sparse && (value === null || value === undefined))) {
      return
    }
    const rung = chosen(ts)
    const point = { ts: startOf(ts), value: value === null || value === undefined ? null : value * scale, live: live(ts) }
    byStart.set(startOf(ts), rung === undefined ? point : { ...point, rung })
  })
  return [...byStart.values()]
}

export function conditionLinesOf(
  book: LevelBook,
  defs: readonly LevelDef[],
  position: number,
  startOf: (ts: number) => number,
  shown?: ReadonlySet<string>,
): ConditionLine[] {
  return defs.filter(isLine).flatMap((def, slot) => {
    if (shown !== undefined && !shown.has(def.key)) {
      return []
    }
    return [{ key: def.key, role: def.role, label: lineTitle(def), slot, points: pointsOf(book, def, position, startOf) }]
  })
}

function markCondition(mark: LevelMarkRow): ((condition: string | null) => boolean) | null {
  if (mark.kind === 'exit') {
    return (condition) => exitIndexOf(condition) === mark.index
  }
  return mark.kind === 'entry' || mark.kind === 'spent' ? (condition) => condition === `entry:${mark.side}` : null
}

function markText(mark: LevelMarkRow, def: LevelDef, value: number, bySide: boolean) {
  const name = conditionName(def.condition, bySide)
  if (mark.kind === 'spent') {
    return `${name}: an edge at ${istSeconds(mark.ts)} not taken, ${(mark.spent ?? '').replaceAll('_', ' ')}`
  }
  return `${name} fired at ${istSeconds(mark.ts)} on its ${lineTitle(def)} at ${PRICE.format(value)}`
}

export function conditionMarksOf(book: LevelBook, defs: readonly LevelDef[], lines: readonly ConditionLine[], position: number): ConditionMark[] {
  const bySide = isBySide(book.defs)
  return book.marks.flatMap((mark) => {
    const isOf = markCondition(mark)
    if (isOf === null || mark.ts > position) {
      return []
    }
    const drawn = (each: LevelDef) => isOf(each.condition) && each.role !== 'rung' && lines.some((line) => line.key === each.key)
    const def = defs.find((each) => drawn(each) && each.role !== 'level') ?? defs.find(drawn)
    const line = lines.find((each) => each.key === def?.key)
    const point = lastAtOrBefore(line?.points.filter((each) => each.value !== null) ?? [], mark.ts, (each) => each.ts)
    if (def === undefined || point === undefined || point.value === null) {
      return []
    }
    return [{ ts: mark.ts, value: point.value, spent: mark.kind === 'spent', text: markText(mark, def, point.value, bySide) }]
  })
}

export function placedMarks(marks: readonly ConditionMark[], startOf: (ts: number) => number): ConditionMark[] {
  return marks.map((mark) => ({ ...mark, ts: startOf(mark.ts) }))
}
