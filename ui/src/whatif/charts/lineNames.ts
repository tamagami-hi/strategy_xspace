import type { ChartTheme } from '../../charts/chartTheme'
import { rootFontPixels } from '../../charts/figures'
import type { Shown } from './cloud'
import type { TimedLevels } from './levels'
import { type Look, type Place, type Scope, levelLook, lineLook, stroke } from './paint'

const NAME_REM = 0.75
const SMALL_NAME_REM = 0.6875
const LEVEL_REM = 0.6875
const GAP_REM = 0.375
const SAMPLE_REM = 1.25
const SMALL_GAP_REM = 0.25
const APART_REM = 0.875
const LEAST_WIDTH_REM = 24
const READING_REM = 2.75
const BESIDE_READING = 0.6
const HALO_REM = 0.1875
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

function endInView({ minutes, levels }: TimedLevels, { x, y }: Place, width: number) {
  const at = levels.findLastIndex((level, each) => level !== null && x(minutes[each]) <= width)
  const [level, end] = [levels[at] ?? null, at === -1 ? -1 : x(minutes[at])]
  const top = level === null ? null : y(level)
  return top === null || end < 0 ? null : { x: end, y: top }
}

function namesOf({ drawing, real, levels }: Shown, place: Place, width: number, theme: ChartTheme): Name[] {
  const lines = (drawing?.lines ?? []).map(({ name, words, short, levels: path }) => ({
    words,
    short,
    look: lineLook(name, theme),
    path: { minutes: drawing?.minutes ?? [], levels: path },
  }))
  const still = levels.filter(({ across }) => !across).map((level) => ({ words: level.words, short: '', look: levelLook(level.look, theme), path: level }))
  const all = [...lines, ...(real === null ? [] : [{ ...REAL_DAY, look: lineLook('real', theme), path: real }]), ...still]
  return all.flatMap(({ path, ...name }) => {
    const end = endInView(path, place, width)
    return end === null ? [] : [{ ...name, ...end }]
  })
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

function paintEnds(scope: Scope, shown: Shown, place: Place, theme: ChartTheme) {
  const { context, mediaSize } = scope
  const root = rootFontPixels()
  const gap = GAP_REM * root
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
  const grade = grades.find((each) => names.every((name) => name.x + gap + widthIn(each, name) <= mediaSize.width)) ?? grades[grades.length - 1]
  const written = names.filter((name) => grade.textOf(name) !== '')
  context.textBaseline = 'middle'
  apart(written, APART_REM * root, mediaSize.height).forEach((name) => {
    const left = Math.min(name.x + gap, mediaSize.width - widthIn(grade, name))
    if (grade.sample > 0) {
      stroke(scope, [{ x: left, y: name.y }, { x: left + SAMPLE_REM * root, y: name.y }], name.look)
    }
    write(scope, grade.textOf(name), left + grade.sample, name.y, theme)
  })
}

function paintLevelWords(scope: Scope, { levels }: Shown, { x, y }: Place, theme: ChartTheme) {
  const { context, mediaSize } = scope
  const root = rootFontPixels()
  if (mediaSize.width < LEAST_WIDTH_REM * root) {
    return
  }
  const left = (top: number) => (top < READING_REM * root ? BESIDE_READING * mediaSize.width : SMALL_GAP_REM * root)
  const across = levels.filter((level) => level.across).flatMap(({ words, minutes, levels: [level] }) => {
    const top = level === null ? null : y(level)
    return top === null || top < 0 || top > mediaSize.height ? [] : [{ words, x: Math.max(left(top), x(minutes[0]) + SMALL_GAP_REM * root), y: top }]
  })
  context.font = `${LEVEL_REM}rem ${theme.body}`
  context.textBaseline = 'bottom'
  apart(across, LEVEL_REM * root, mediaSize.height).forEach((name) => write(scope, name.words, name.x, name.y, theme))
}

export function paintNames(scope: Scope, shown: Shown, place: Place, theme: ChartTheme) {
  paintEnds(scope, shown, place, theme)
  paintLevelWords(scope, shown, place, theme)
}
