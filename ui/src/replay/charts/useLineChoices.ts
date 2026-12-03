import { useMemo } from 'react'
import type { LevelDef } from '../../api/types/replay'
import { isBySide } from './conditionLines'
import type { ChartSource } from './source'
import { type LineChoice, keysOn, lineChoicesOf } from './strategyLines'

const NO_CHOICES: LineChoice[] = []
const NONE_ON: readonly string[] = []

export function useLineChoices(
  strategy: string | null,
  source: ChartSource,
  lines: readonly LevelDef[],
  on: readonly string[] = NONE_ON,
  defs: readonly LevelDef[] = lines,
) {
  const own = source.kind === 'condition'
  const bySide = useMemo(() => isBySide(defs), [defs])
  const choices = useMemo(() => (own ? NO_CHOICES : lineChoicesOf(strategy ?? '', lines, bySide)), [own, strategy, lines, bySide])
  const shown = useMemo(() => (own ? new Set(lines.map((def) => def.key)) : keysOn(choices, on)), [own, lines, choices, on])
  return { choices, on, shown }
}
