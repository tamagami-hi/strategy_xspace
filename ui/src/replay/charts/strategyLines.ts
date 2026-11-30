import type { LevelDef } from '../../api/types/replay'
import { lineTitle } from './conditionLines'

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

function rungsOf(strategy: string, owner: LevelDef, rungs: readonly LevelDef[]): LineChoice {
  const labels = rungs.map((rung) => rung.label)
  return {
    id: idOf(strategy, `${owner.key}:rungs`, owner.label),
    label: rungsLabel(labels),
    title: `The rungs of ${lineTitle(owner)}: ${labels.join(', ')}`,
    keys: rungs.map((rung) => rung.key),
    slot: null,
  }
}

export function lineChoicesOf(strategy: string, lines: readonly LevelDef[]): LineChoice[] {
  return lines.flatMap((def, slot): LineChoice[] => {
    if (def.role === 'rung') {
      return []
    }
    const title = lineTitle(def)
    const own = { id: idOf(strategy, def.key, def.label), label: shortened(title), title, keys: [def.key], slot }
    const rungs = lines.filter((each) => each.role === 'rung' && each.key.replace(RUNG_OF, '') === def.key)
    return rungs.length === 0 ? [own] : [own, rungsOf(strategy, def, rungs)]
  })
}

export function keysOn(choices: readonly LineChoice[], on: readonly string[]): Set<string> {
  return new Set(choices.filter((choice) => on.includes(choice.id)).flatMap((choice) => choice.keys))
}
