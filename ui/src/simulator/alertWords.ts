import type { AlertAsked, AlertCrosses, AlertKind, BookAlert } from '../api/types/book'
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
const FROM = { above: 'below', below: 'above' } as const

export const CROSSINGS: readonly (readonly [AlertCrosses, string])[] = [
  ['above', 'Crosses above'],
  ['below', 'Crosses below'],
]

export function crossesOf(value: string): AlertCrosses | null {
  return CROSSINGS.find(([each]) => each === value)?.[0] ?? null
}

export function crosses(kind: AlertKind) {
  return kind === 'delta' || kind === 'underlying'
}

export function levelLabel(kind: AlertKind) {
  return kind === 'delta' ? 'Level' : 'Level in ₹'
}

export function askedOf(kind: AlertKind, text: string, way: AlertCrosses | null): AlertAsked | null {
  const typed = text.trim()
  if (kind === 'delta') {
    return NUMBER.test(typed) && way !== null ? { kind, level: Number(typed), crosses: way } : null
  }
  if (!RUPEES.test(typed)) {
    return null
  }
  const paise = Math.round(Number(typed) * 100)
  if (paise < 1) {
    return null
  }
  if (kind === 'underlying') {
    return way === null ? null : { kind, level_paise: paise, crosses: way }
  }
  return { kind, level_paise: paise }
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
  const moving = alert.crosses !== undefined ? `crosses ${alert.crosses}` : alert.watching === null ? 'crossing' : `${alert.watching} to`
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
  if (alert.watching !== null || !crosses(alert.kind)) {
    return 'Waiting'
  }
  return alert.crosses === undefined ? 'Waiting for a known value off the level' : `Waiting for a known value ${FROM[alert.crosses]} the level`
}

export function firedText(alert: BookAlert, underlying: string) {
  const level = levelShown(alert)
  const went = alert.crosses !== undefined ? `crossed ${alert.crosses}` : alert.watching === null ? 'crossed to' : `${WENT[alert.watching]} to`
  const what = {
    target: `the MTM reached its target of ${level}`,
    stop_loss: `the MTM reached its stop-loss of ${level}`,
    delta: `the book’s delta ${went} ${level}`,
    underlying: `${underlying} ${went} ${level}`,
  }[alert.kind]
  return `Alert ${alert.id} fired: ${what}, at ${firedValue(alert)}`
}
