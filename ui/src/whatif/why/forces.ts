import type { Force, Missing, WhatIfLineName, WhatIfPaise, WhyMoved } from '../../api/types/whatif'
import { formatRupees } from '../../format/rupees'
import { istTime } from '../../format/time'
import { UNKNOWN, known } from '../../format/unknown'
import { whyMissing } from '../reasonWords'

export interface ForceRow {
  key: string
  name: string
  paise: WhatIfPaise
  gamma: WhatIfPaise
  says: string | null
}

const NAMES: readonly (readonly [Force, string, string])[] = [
  ['index_paise', 'The index', 'why.index'],
  ['time_paise', 'Time', 'why.time'],
  ['volatility_paise', 'Volatility', 'why.volatility'],
  ['smile_paise', 'The smile', 'why.smile'],
  ['futures_gap_paise', 'The futures gap', 'why.futures_gap'],
]
const ONE_WITH_TIME = 'one_with_time'
const TOGETHER = 'Late on an expiry day the real prices do not tell the two apart.'

export function signedRupees(paise: number) {
  const sign = paise < 0 ? '−' : '+'
  return `${paise === 0 ? '' : sign}${formatRupees(Math.abs(paise))}`
}

function gammaText(index: WhatIfPaise, gamma: WhatIfPaise) {
  if (index === null) {
    return null
  }
  return gamma === null
    ? `How much of it is gamma is ${UNKNOWN}.`
    : `Of it ${signedRupees(index - gamma)} is delta times the move and ${signedRupees(gamma)} is gamma, what the index did beyond that.`
}

function rowOf(why: WhyMoved, missing: Missing, [key, name, field]: (typeof NAMES)[number]): ForceRow {
  const paise = why[key]
  const row = { key, name, paise, gamma: null, says: paise === null ? `Not known: ${whyMissing(missing, field)}.` : null }
  if (key !== 'index_paise' || paise === null) {
    return row
  }
  const gamma = why.index_beyond_delta_paise ?? null
  return { ...row, gamma, says: gammaText(paise, gamma) }
}

function isOneWithTime(missing: Missing, field: string) {
  return missing[field] === ONE_WITH_TIME
}

export function forceRows(why: WhyMoved, line: WhatIfLineName, missing: Missing): ForceRow[] {
  const isTogether = isOneWithTime(missing, 'why.volatility')
  const rows = NAMES.filter(([, , field]) => !isOneWithTime(missing, field)).map((each) => rowOf(why, missing, each))
  const forces = rows.map((row) => (isTogether && row.key === 'time_paise' ? { ...row, name: 'Time and volatility', says: row.says ?? TOGETHER } : row))
  if (line !== 'real') {
    return forces
  }
  const left = why.left_over_paise
  const says = left === null ? `Not known: ${whyMissing(missing, 'why.left_over')}.` : "The real price less the rule's."
  return [...forces, { key: 'left_over', name: 'Not explained', paise: left, gamma: null, says }]
}

export type Sum = 'whole' | 'missed' | 'open'

export function sumOf(rows: readonly ForceRow[], { from_paise: from, to_paise: to }: WhyMoved): Sum {
  if (from === null || to === null || rows.some(({ paise }) => paise === null)) {
    return 'open'
  }
  return rows.reduce((sum, { paise }) => sum + (paise ?? 0), 0) === to - from ? 'whole' : 'missed'
}

export function movedText({ from_paise: from, to_paise: to }: WhyMoved, line: WhatIfLineName, ts: number) {
  const whence = line === 'real' ? 'at the start' : 'where the line begins'
  const moved = from === null || to === null ? '' : `: ${signedRupees(to - from)}`
  return `From ${known(from, formatRupees)} ${whence} to ${known(to, formatRupees)} at ${istTime(ts)}${moved}.`
}
