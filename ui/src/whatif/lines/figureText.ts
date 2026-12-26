import { UNKNOWN } from '../../format/unknown'

const PAISE_PER_RUPEE = 100
const READ_WHOLE_FROM_PAISE = 1_000_000
const MINUS = '−'
const WHOLE = new Intl.NumberFormat('en-IN', { maximumFractionDigits: 0 })
const TO_THE_PAISA = new Intl.NumberFormat('en-IN', { minimumFractionDigits: 2, maximumFractionDigits: 2 })

type Value = number | null

function signed(value: number, text: string) {
  if (value === 0) {
    return text
  }
  return `${value < 0 ? MINUS : '+'}${text}`
}

export function levelText(paise: Value) {
  if (paise === null) {
    return UNKNOWN
  }
  return (paise >= READ_WHOLE_FROM_PAISE ? WHOLE : TO_THE_PAISA).format(paise / PAISE_PER_RUPEE)
}

export function pointsText(paise: Value, level: Value) {
  if (paise === null) {
    return UNKNOWN
  }
  const format = level !== null && level < READ_WHOLE_FROM_PAISE ? TO_THE_PAISA : WHOLE
  return signed(paise, format.format(Math.abs(paise) / PAISE_PER_RUPEE))
}

export function percentText(percent: Value) {
  return percent === null ? UNKNOWN : signed(percent, `${Math.abs(percent).toFixed(2)}%`)
}

export function premiumText(paise: Value) {
  return paise === null ? UNKNOWN : TO_THE_PAISA.format(paise / PAISE_PER_RUPEE)
}
