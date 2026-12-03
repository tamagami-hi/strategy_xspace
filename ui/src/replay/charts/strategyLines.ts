import type { LevelDef } from '../../api/types/replay'
import { conditionName, lineTitle } from './conditionLines'

const LONGEST = 40
const ELLIPSIS = '…'
const RUNG_OF = /:rung:\d+$/
const LENGTH = /^(\d+) (min|s)$/
const SECONDS_IN = { min: 60, s: 1 } as const
const FEWEST_FIBONACCI = 3

export interface LineChoice {
  id: string
  label: string
  title: string
  keys: readonly string[]
  slot: number | null
  formerIds: readonly string[]
}

interface Ladder {
  owner: LevelDef
  rungs: readonly LevelDef[]
}

interface Length {
  label: string
  value: number
  unit: keyof typeof SECONDS_IN
}

function idOf(strategy: string, key: string, text: string) {
  return JSON.stringify([strategy, key, text])
}

function groupsOf(text: string): (readonly [number, number])[] {
  const groups: (readonly [number, number])[] = []
  let depth = 0
  let opened = 0
  for (let at = 0; at < text.length; at += 1) {
    if (text[at] === '(' && depth++ === 0) {
      opened = at
    } else if (text[at] === ')' && depth > 0 && --depth === 0) {
      groups.push([opened, at])
    }
  }
  return groups
}

export function shortened(text: string): string {
  if (text.length <= LONGEST) {
    return text
  }
  const inside = ([open, close]: readonly [number, number]) => close - open - 1
  const folded = new Set<readonly [number, number]>()
  let length = text.length
  for (const group of groupsOf(text).toSorted((left, right) => inside(right) - inside(left))) {
    if (length <= LONGEST || inside(group) <= 1) {
      break
    }
    folded.add(group)
    length -= inside(group) - 1
  }
  const kept = [...folded]
    .toSorted(([left], [right]) => right - left)
    .reduce((shown, [open, close]) => `${shown.slice(0, open + 1)}${ELLIPSIS}${shown.slice(close)}`, text)
  return kept.length <= LONGEST ? kept : `${kept.slice(0, LONGEST - 1).trimEnd()}${ELLIPSIS}`
}

function lengthOf(label: string): Length | null {
  const found = LENGTH.exec(label)
  return found === null ? null : { label, value: Number(found[1]), unit: found[2] as Length['unit'] }
}

function isFibonacci(value: number) {
  let pair = [1, 2]
  while (pair[1] < value) {
    pair = [pair[1], pair[0] + pair[1]]
  }
  return pair.includes(value)
}

export function rungsLabel(labels: readonly string[]): string {
  const lengths = labels.map(lengthOf)
  if (lengths.some((length) => length === null)) {
    return `Rungs (${labels.join(', ')})`
  }
  const known = (lengths as Length[]).toSorted((left, right) => left.value * SECONDS_IN[left.unit] - right.value * SECONDS_IN[right.unit])
  const [shortest, longest] = [known[0], known[known.length - 1]]
  const oneUnit = known.every((length) => length.unit === shortest.unit)
  const span = oneUnit ? `${shortest.value} to ${longest.label}` : `${shortest.label} to ${longest.label}`
  const fibonacci = oneUnit && known.length >= FEWEST_FIBONACCI && known.every((length) => isFibonacci(length.value))
  return `${fibonacci ? 'Fibonacci rungs' : 'Rungs'} (${shortest === longest ? shortest.label : span})`
}

function rungsTitle(ladders: readonly Ladder[], labels: readonly string[], bySide: boolean) {
  const owners =
    ladders.length === 1
      ? lineTitle(ladders[0].owner)
      : ladders.map(({ owner }) => `${lineTitle(owner)} (${conditionName(owner.condition, bySide)})`).join(' and ')
  return `The rungs of ${owners}: ${labels.join(', ')}`
}

function rungsOf(strategy: string, ladders: readonly Ladder[], bySide: boolean): LineChoice {
  const [first, ...others] = ladders
  const labels = first.rungs.map((rung) => rung.label)
  const idOfRungs = ({ owner }: Ladder) => idOf(strategy, `${owner.key}:rungs`, owner.label)
  return {
    id: idOfRungs(first),
    label: rungsLabel(labels),
    title: rungsTitle(ladders, labels, bySide),
    keys: ladders.flatMap(({ rungs }) => rungs.map((rung) => rung.key)),
    slot: null,
    formerIds: others.map(idOfRungs),
  }
}

function laddersOf(lines: readonly LevelDef[]): Ladder[] {
  return lines.flatMap((def): Ladder[] => {
    const rungs = def.role === 'rung' ? [] : lines.filter((each) => each.role === 'rung' && each.key.replace(RUNG_OF, '') === def.key)
    return rungs.length === 0 ? [] : [{ owner: def, rungs }]
  })
}

function lineChoice(strategy: string, def: LevelDef, slot: number, bySide: boolean): LineChoice {
  const name = conditionName(def.condition, bySide)
  const title = lineTitle(def)
  return { id: idOf(strategy, def.key, def.label), label: `${name}: ${shortened(title)}`, title: `${name}: ${title}`, keys: [def.key], slot, formerIds: [] }
}

export function lineChoicesOf(strategy: string, lines: readonly LevelDef[], bySide = false): LineChoice[] {
  const ladders = laddersOf(lines)
  return lines.flatMap((def, slot): LineChoice[] => {
    if (def.role === 'rung') {
      return []
    }
    const own = lineChoice(strategy, def, slot, bySide)
    const same = ladders.filter(({ owner }) => owner.label === def.label)
    return same[0]?.owner === def ? [own, rungsOf(strategy, same, bySide)] : [own]
  })
}

export function isTicked(choice: LineChoice, on: readonly string[]) {
  return [choice.id, ...choice.formerIds].some((id) => on.includes(id))
}

export function keysOn(choices: readonly LineChoice[], on: readonly string[]): Set<string> {
  return new Set(choices.filter((choice) => isTicked(choice, on)).flatMap((choice) => choice.keys))
}
