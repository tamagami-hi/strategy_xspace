import type { AlertAsked, AlertKind, BookAlert } from '../api/types/book'
import { formatRupees } from '../format/rupees'
import { istSeconds } from '../format/time'
import { known } from '../format/unknown'

export const ALERT_KINDS: readonly (readonly [AlertKind, string])[] = [
  ['target', 'Target on the MTM'],
  ['stop_loss', 'Stop-loss on the MTM'],
  ['delta', 'Delta'],
  ['underlying', 'The underlying'],
]

const RUPEES = /^\d+(\.\d{1,2})?$/
const NUMBER = /^-?\d+(\.\d+)?$/
const WENT = { rising: 'rose', falling: 'fell' } as const

export function levelLabel(kind: AlertKind) {
  return kind === 'delta' ? 'Level' : 'Level in ₹'
}

export function askedOf(kind: AlertKind, text: string): AlertAsked | null {
  const typed = text.trim()
  if (kind === 'delta') {
    return NUMBER.test(typed) ? { kind, level: Number(typed) } : null
  }
  if (!RUPEES.test(typed)) {
    return null
  }
  const paise = Math.round(Number(typed) * 100)
  return paise >= 1 ? { kind, level_paise: paise } : null
}

export function levelText(alert: BookAlert) {
  return alert.kind === 'delta' ? String(alert.level) : String(alert.level_paise / 100)
}

function deltaText(delta: number) {
  return delta.toFixed(2)
}

function levelShown(alert: BookAlert) {
  return alert.kind === 'delta' ? deltaText(alert.level) : formatRupees(alert.level_paise)
}

function firedValue(alert: BookAlert) {
  return alert.kind === 'delta' ? known(alert.fired_delta, deltaText) : known(alert.fired_paise, formatRupees)
}

export function alertText(alert: BookAlert, underlying: string) {
  const level = levelShown(alert)
  const moving = alert.watching === null ? 'crossing' : `${alert.watching} to`
  switch (alert.kind) {
    case 'target':
      return `Target on the MTM at ${level}`
    case 'stop_loss':
      return `Stop-loss on the MTM at ${level}`
    case 'delta':
      return `The book’s delta ${moving} ${level}`
    case 'underlying':
      return `${underlying} ${moving} ${level}`
  }
}

export function alertStatus(alert: BookAlert) {
  if (alert.fired_ts !== null) {
    return `Fired at ${istSeconds(alert.fired_ts)} at ${firedValue(alert)}`
  }
  return alert.watching === null && (alert.kind === 'delta' || alert.kind === 'underlying')
    ? 'Waiting for a known value off the level'
    : 'Waiting'
}

export function firedText(alert: BookAlert, underlying: string) {
  const level = levelShown(alert)
  const went = alert.watching === null ? 'crossed' : WENT[alert.watching]
  const what = {
    target: `the MTM reached its target of ${level}`,
    stop_loss: `the MTM reached its stop-loss of ${level}`,
    delta: `the book’s delta ${went} to ${level}`,
    underlying: `${underlying} ${went} to ${level}`,
  }[alert.kind]
  return `Alert ${alert.id} fired: ${what}, at ${firedValue(alert)}`
}
