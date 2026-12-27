import type { ChartTheme } from '../../charts/chartTheme'
import { rootFontPixels } from '../../charts/figures'
import type { Shown } from './cloud'
import type { TimedLevels } from './levels'
import { type Look, type Place, type Scope, closestLook, levelLook, lineLook, stroke } from './paint'

const NAME_REM = 0.75
const SMALL_NAME_REM = 0.6875
const LEVEL_REM = 0.6875
const GAP_REM = 0.375
const SAMPLE_REM = 1.25
const SMALL_GAP_REM = 0.25
const APART_REM = 0.875
const LEAST_WIDTH_REM = 24
const READING_REM = 2.75
const NOTES_REM = 2.25
const BESIDE_READING = 0.6
const LEVELS_END = 0.9
const RANK = { rem: 0.6875, sample: 0.5, wide: 1.75 }
const HALO_REM = 0.1875
const STILL = 'Still'
const REACH = 1.5
export const REAL_DAY = { words: 'The real day', short: 'Real' }

interface Name {
  words: string
  short: string
  look: Look
  x: number
  y: number
}

interface Grade {
  textOf: (name: Name) => string
  sample: number
  rem: number
}

export function apart<End extends { y: number }>(ends: readonly End[], least: number, height: number): End[] {
  const order = ends.map((_, at) => at).toSorted((left, right) => ends[left].y - ends[right].y)
  const ys = order.map((at) => ends[at].y)
  for (let at = 1; at < ys.length; at += 1) {
    ys[at] = Math.max(ys[at], ys[at - 1] + least)
  }
  let floor = height - least / 2
  for (let at = ys.length - 1; at >= 0; at -= 1) {
    ys[at] = Math.min(ys[at], floor)
    floor = ys[at] - least
  }
  return ends.map((end, at) => ({ ...end, y: ys[order.indexOf(at)] }))
}

function besides(y: number, taken: readonly number[], least: number, height: number) {
  const isFree = (place: number) => place >= least / 2 && place <= height - least / 2 && taken.every((each) => Math.round(Math.abs(each - place)) >= Math.round(least))
  const places = [y, ...taken.flatMap((each) => [each - least, each + least])]
  const near = places.filter((place) => isFree(place) && Math.abs(place - y) <= REACH * least)
  return near.toSorted((left, right) => Math.abs(left - y) - Math.abs(right - y)).at(0) ?? null
}

export function sideBySide<Named extends { x: number; y: number; wide: number }>(names: readonly Named[], least: number, right: number): Named[] {
  const placed: Named[] = []
  for (const name of names.toSorted((one, other) => one.y - other.y)) {
    const near = placed.filter(({ y }) => Math.abs(y - name.y) < least)
    const starts = [name.x, ...near.map(({ x, wide }) => x + wide)].filter((x) => x >= name.x && x + name.wide <= right)
    const isFree = (x: number) => near.every((other) => x >= other.x + other.wide || x + name.wide <= other.x)
    const x = starts.toSorted((one, other) => one - other).find(isFree)
    if (x !== undefined) {
      placed.push({ ...name, x })
    }
  }
  return placed
}

function endInView({ minutes, levels }: TimedLevels, { x, y }: Place, width: number) {
  const at = levels.findLastIndex((level, each) => level !== null && x(minutes[each]) <= width)
  const [level, end] = [levels[at] ?? null, at === -1 ? -1 : x(minutes[at])]
  const top = level === null ? null : y(level)
  return top === null || end < 0 ? null : { x: end, y: top }
}

function namesOf({ drawing, real }: Shown, place: Place, width: number, theme: ChartTheme): Name[] {
  const lines = (drawing?.lines ?? []).map(({ name, words, short, levels: path }) => ({
    words,
    short,
    look: lineLook(name, theme),
    path: { minutes: drawing?.minutes ?? [], levels: path },
  }))
  const all = [...lines, ...(real === null ? [] : [{ ...REAL_DAY, look: lineLook('real', theme), path: real }])]
  return all.flatMap(({ path, ...name }) => {
    const end = endInView(path, place, width)
    return end === null ? [] : [{ ...name, ...end }]
  })
}

function stillOf({ levels }: Shown, place: Place, width: number, theme: ChartTheme): Name | null {
  const still = levels.find(({ look }) => look === 'still')
  const end = still === undefined ? null : endInView(still, place, width)
  return end === null ? null : { words: STILL, short: '', look: levelLook('still', theme), ...end }
}

function write({ context }: Scope, words: string, x: number, y: number, { text, surface }: ChartTheme) {
  context.setLineDash([])
  context.lineJoin = 'round'
  context.lineWidth = HALO_REM * rootFontPixels()
  context.strokeStyle = surface
  context.strokeText(words, x, y)
  context.fillStyle = text
  context.fillText(words, x, y)
}

function rankEnds({ closest }: Shown, place: Place, width: number) {
  return closest.flatMap((line) => {
    const end = endInView(line, place, width)
    return end === null ? [] : [{ rank: line.rank, slot: line.slot, ...end }]
  })
}

function paintRanks(scope: Scope, ranks: ReturnType<typeof rankEnds>, theme: ChartTheme) {
  const root = rootFontPixels()
  scope.context.font = `${RANK.rem}rem ${theme.body}`
  apart(ranks, RANK.rem * root, scope.mediaSize.height).forEach(({ rank, slot, x, y }) => {
    const left = x + SMALL_GAP_REM * root
    const right = left + RANK.sample * root
    stroke(scope, [{ x: left, y }, { x: right, y }], { ...closestLook(slot, theme), rem: 0.1875 })
    write(scope, String(rank), right + 0.125 * root, y, theme)
  })
}

function paintEnds(scope: Scope, shown: Shown, place: Place, theme: ChartTheme) {
  const { context, mediaSize } = scope
  const root = rootFontPixels()
  const ranks = rankEnds(shown, place, mediaSize.width)
  const hasRanks = ranks.length > 0 && ranks.length * RANK.rem * root <= mediaSize.height
  const gapOf = ({ sample: long }: Grade) => (GAP_REM + (hasRanks && long > 0 ? RANK.wide : 0)) * root
  const sample = (SAMPLE_REM + SMALL_GAP_REM) * root
  const names = namesOf(shown, place, mediaSize.width, theme)
  const grades: Grade[] = [
    { textOf: ({ words }) => words, sample, rem: NAME_REM },
    { textOf: ({ short }) => short, sample, rem: NAME_REM },
    { textOf: ({ short }) => short, sample: 0, rem: SMALL_NAME_REM },
  ]
  const widthIn = (grade: Grade, name: Name) => {
    context.font = `${grade.rem}rem ${theme.body}`
    return grade.sample + context.measureText(grade.textOf(name)).width
  }
  const fits = (each: Grade, name: Name) => name.x + gapOf(each) + widthIn(each, name) <= mediaSize.width
  const grade = grades.find((each) => names.every((name) => fits(each, name))) ?? grades[grades.length - 1]
  const least = APART_REM * root
  const written = apart(names, least, mediaSize.height)
  const still = grade === grades[0] ? stillOf(shown, place, mediaSize.width, theme) : null
  const beside = still === null ? null : besides(still.y, written.map(({ y }) => y), least, mediaSize.height)
  const all = still === null || beside === null || !fits(grade, still) ? written : [...written, { ...still, y: beside }]
  context.textBaseline = 'middle'
  if (hasRanks && grade.sample > 0) {
    paintRanks(scope, ranks, theme)
  }
  all.forEach((name) => {
    const left = Math.min(name.x + gapOf(grade), mediaSize.width - widthIn(grade, name))
    if (grade.sample > 0) {
      stroke(scope, [{ x: left, y: name.y }, { x: left + SAMPLE_REM * root, y: name.y }], name.look)
    }
    write(scope, grade.textOf(name), left + grade.sample, name.y, theme)
  })
}

function paintLevelWords(scope: Scope, { levels, hasLongNote = false }: Shown, { x, y }: Place, theme: ChartTheme) {
  const { context, mediaSize } = scope
  const root = rootFontPixels()
  if (mediaSize.width < LEAST_WIDTH_REM * root) {
    return
  }
  const isByTheNotes = (top: number) => top > mediaSize.height - NOTES_REM * root
  const left = (top: number) => (top < READING_REM * root || isByTheNotes(top) ? BESIDE_READING * mediaSize.width : SMALL_GAP_REM * root)
  context.font = `${LEVEL_REM}rem ${theme.body}`
  const across = levels.filter((level) => level.across).flatMap(({ words, minutes, levels: [level] }) => {
    const top = level === null ? null : y(level)
    return top === null || top < 0 || top > mediaSize.height || (hasLongNote && isByTheNotes(top)) ? [] : [{ words, x: Math.max(left(top), x(minutes[0]) + SMALL_GAP_REM * root), y: top, wide: context.measureText(words).width + GAP_REM * 2 * root }]
  })
  context.textBaseline = 'bottom'
  sideBySide(across, LEVEL_REM * root, LEVELS_END * mediaSize.width).forEach((name) => write(scope, name.words, name.x, name.y, theme))
}

export function paintNames(scope: Scope, shown: Shown, place: Place, theme: ChartTheme) {
  paintEnds(scope, shown, place, theme)
  paintLevelWords(scope, shown, place, theme)
}
