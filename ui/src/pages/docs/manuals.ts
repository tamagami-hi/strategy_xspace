import claude from '@manual/claude.md?raw'
import expressions from '@manual/expressions.md?raw'
import gettingStarted from '@manual/getting-started.md?raw'
import simulator from '@manual/simulator.md?raw'
import strategies from '@manual/strategies.md?raw'
import sweeps from '@manual/sweeps.md?raw'
import whatIf from '@manual/what-if.md?raw'

export interface Manual {
  id: string
  file: string
  source: string
}

export const MANUAL_IDS = ['getting-started', 'strategies', 'expressions', 'sweeps', 'simulator', 'what-if', 'claude'] as const

type ManualId = (typeof MANUAL_IDS)[number]

const NAMES: Record<ManualId, string> = {
  'getting-started': 'getting started',
  strategies: 'strategies',
  expressions: 'expressions',
  sweeps: 'sweeps',
  simulator: 'the simulator',
  'what-if': 'What if',
  claude: 'Claude',
}

export const MANUAL_NAMES: readonly string[] = MANUAL_IDS.map((id) => NAMES[id])

const SOURCES: Record<ManualId, string> = {
  'getting-started': gettingStarted,
  strategies,
  expressions,
  sweeps,
  simulator,
  'what-if': whatIf,
  claude,
}

export const MANUALS: readonly Manual[] = MANUAL_IDS.map((id) => ({ id, file: `${id}.md`, source: SOURCES[id] }))
