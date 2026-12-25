import { formatRupees } from '../format/rupees'

const PERCENT = 100
const PERCENT_PLACES = 2
const SMALLEST_PERCENT = 0.01

export interface CurveUnit {
  of: (paise: number) => number
  text: (value: number) => string
  step: number
}

export const RUPEES: CurveUnit = { of: (paise) => paise, text: formatRupees, step: 1 }

function percentText(value: number) {
  const shown = value.toFixed(PERCENT_PLACES)
  return `${Number(shown) === 0 ? (0).toFixed(PERCENT_PLACES) : shown}%`
}

export function percentOfCapital(capitalPaise: number): CurveUnit {
  return { of: (paise) => (paise / capitalPaise) * PERCENT, text: percentText, step: SMALLEST_PERCENT }
}
