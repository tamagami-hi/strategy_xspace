import expressions from '@manual/expressions.md?raw'
import strategies from '@manual/strategies.md?raw'
import sweeps from '@manual/sweeps.md?raw'

export interface Manual {
  id: string
  file: string
  source: string
}

export const MANUAL_IDS = ['strategies', 'expressions', 'sweeps'] as const

const SOURCES: Record<(typeof MANUAL_IDS)[number], string> = { strategies, expressions, sweeps }

export const MANUALS: readonly Manual[] = MANUAL_IDS.map((id) => ({ id, file: `${id}.md`, source: SOURCES[id] }))
