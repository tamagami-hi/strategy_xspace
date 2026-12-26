import type { GreeksAt, Missing, WhatIfLineName, WhatIfPaise, WhatIfSetting } from '../api/types/whatif'
import { formatRupees } from '../format/rupees'
import { pointsText } from './timeWords'
import { reasonWords } from './reasonWords'

export interface Measure {
  name: string
  says: string
  read: (greeks: GreeksAt) => number | null
  write: (value: number) => string
}

const DELTA_PLACES = 2
const GAMMA_PLACES = 4
export const LINES: readonly WhatIfLineName[] = ['lower', 'normal', 'upper', 'added', 'real']
export const LINE_NAMES: Record<WhatIfLineName, string> = { lower: 'Lower', normal: 'Normal', upper: 'Upper', added: 'Added', real: 'Real' }
const SIMPLY_ABSENT: readonly (string | undefined)[] = ['no_added_line', 'not_reached_yet']

const THETA: Measure = {
  name: 'Theta',
  says: 'For the next hour, counted by how much the market usually moves in it. The replay counts by the wall clock.',
  read: (greeks) => greeks.theta_next_hour_paise,
  write: formatRupees,
}

function stepName(step: WhatIfPaise, way: 'up' | 'down') {
  return `${step === null ? 'One strike' : pointsText(step)} ${way}`
}

function money(name: string, says: string, read: Measure['read']): Measure {
  return { name, says, read, write: formatRupees }
}

export function measuresOf({ strikes }: WhatIfSetting, withTheta: boolean, withSmile: boolean): Measure[] {
  const up = stepName(strikes.step_paise, 'up')
  const down = stepName(strikes.step_paise, 'down')
  return [
    money('Price', 'By the rule', (greeks) => greeks.price_paise),
    { name: 'Delta', says: 'For one point of the index, volatility held', read: ({ delta }) => delta, write: (value) => value.toFixed(DELTA_PLACES) },
    { name: 'Gamma', says: 'What delta gains on that point', read: ({ gamma }) => gamma, write: (value) => value.toFixed(GAMMA_PLACES) },
    ...(withTheta ? [THETA] : []),
    money('Vega', 'For one point more of the yearly volatility, the index held', (greeks) => greeks.vega_a_point_paise),
    money(up, 'Priced again there, volatility held', (greeks) => greeks.one_strike_up_paise),
    money(down, 'Priced again there, volatility held', (greeks) => greeks.one_strike_down_paise),
    ...(withSmile
      ? [
          money(`${up}, the smile moving`, 'Priced again there, volatility answering the move', (greeks) => greeks.one_strike_up_with_the_smile_paise),
          money(`${down}, the smile moving`, 'Priced again there, volatility answering the move', (greeks) => greeks.one_strike_down_with_the_smile_paise),
        ]
      : []),
  ]
}

export function linesThere(lines: Readonly<Record<WhatIfLineName, GreeksAt | null>>) {
  return LINES.flatMap((line) => {
    const greeks = lines[line]
    return greeks === null ? [] : [{ line, name: LINE_NAMES[line], greeks }]
  })
}

function named(lines: readonly WhatIfLineName[]) {
  const names = lines.map((line, at) => (at === 0 ? LINE_NAMES[line] : LINE_NAMES[line].toLowerCase()))
  const last = names.at(-1) ?? ''
  return names.length === 1 ? `${last} is` : `${names.slice(0, -1).join(', ')} and ${last} are`
}

export function linesNotShown(lines: Readonly<Record<WhatIfLineName, GreeksAt | null>>, missing: Missing): string[] {
  const reasonOf = (line: WhatIfLineName) => missing[`lines.${line}`]
  const absent = LINES.filter((line) => lines[line] === null && !SIMPLY_ABSENT.includes(reasonOf(line)))
  const reasons = [...new Set(absent.map(reasonOf))]
  return reasons.map((reason) => `${named(absent.filter((line) => reasonOf(line) === reason))} not shown: ${reasonWords(reason)}.`)
}
