import { type CheckKind, type ReentryKind, type ReentryOn, boundName } from './draft'

const WHOLE_MINUTE = /^(\d\d:\d\d):00$/
export const GAP = '…'

const REENTRY_WORDS: Record<ReentryKind, string> = {
  re_cost: 'at cost',
  re_cost_reverse: 'at cost, reversed,',
  re_asap: 'straight away',
  re_asap_reverse: 'straight away, reversed,',
  re_momentum: 'on momentum',
  re_momentum_reverse: 'on momentum, reversed,',
}

const REENTRY_AFTER: Record<ReentryOn, string> = { stop_loss: 'stop', target: 'target', both: 'stop or target' }

export function listed(items: readonly string[], last = 'and') {
  return items.length < 2 ? items.join('') : `${items.slice(0, -1).join(', ')} ${last} ${items[items.length - 1]}`
}

export function said(items: readonly (string | null)[]): string[] {
  return items.filter((item) => item !== null && item !== '') as string[]
}

export function sentence(text: string) {
  return `${text.charAt(0).toUpperCase()}${text.slice(1)}.`
}

export function isUnset(...texts: string[]) {
  return texts.every((text) => text.trim() === '')
}

export function time(text: string) {
  const name = boundName(text)
  if (name !== null) {
    return `parameter ${name}`
  }
  if (isUnset(text)) {
    return 'an unset time'
  }
  return WHOLE_MINUTE.exec(text)?.[1] ?? text
}

function value(text: string, shown: (text: string) => string) {
  const name = boundName(text)
  if (name !== null) {
    return `parameter ${name}`
  }
  return shown(isUnset(text) ? GAP : text)
}

export const rupees = (text: string) => value(text, (each) => `₹${each}`)
export const percent = (text: string) => value(text, (each) => `${each}%`)
export const plain = (text: string) => value(text, (each) => each)

export function amount(kind: 'pct' | 'points' | string, text: string) {
  return kind === 'pct' ? percent(text) : rupees(text)
}

export function checkWords(kind: CheckKind, timeframe: string): string | null {
  if (kind === 'ltp') {
    return null
  }
  return kind === 'touch' ? 'on the touch' : `on the ${timeframe} candle's close`
}

export function lockWords(at: string, profit: string, every: string, by: string): string | null {
  return isUnset(at, profit, every, by) ? null : `${rupees(profit)} at ${rupees(at)}, then ${rupees(by)} for every ${rupees(every)}`
}

function times(count: string) {
  if (count.trim() === '1') {
    return 'once'
  }
  return isUnset(count) ? 'an unset number of times' : `up to ${plain(count)} times`
}

export function reentryWords(kind: 'none' | ReentryKind, on: ReentryOn, count: string, whose: string): string | null {
  return kind === 'none' ? null : `re-enters ${times(count)} ${REENTRY_WORDS[kind]} after ${whose} ${REENTRY_AFTER[on]}`
}
