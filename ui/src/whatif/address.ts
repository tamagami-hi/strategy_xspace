import type { DaySource } from '../api/types/replay'
import { typedSecond } from '../simulator/days'

export interface WhatIfAddress {
  data?: 'live'
  underlying?: string
  date?: string
  minute?: string
  source?: 'seconds'
  seed?: number
  rule?: number
}

export interface Question {
  underlying: string
  date: string
  minute: string
  source: DaySource
}

const DAY = /^\d{4}-\d{2}-\d{2}$/
const MINUTE = /^([01]\d|2[0-3]):[0-5]\d$/
const MOST_SEED = 4_294_967_295

function matching(value: unknown, form: RegExp) {
  return typeof value === 'string' && form.test(value) ? value : undefined
}

function wholeUpTo(value: unknown, most: number) {
  return Number.isInteger(value) && Number(value) >= 0 && Number(value) <= most ? Number(value) : undefined
}

export function readAddress(search: Record<string, unknown>): WhatIfAddress {
  return {
    data: search.data === 'live' ? 'live' : undefined,
    underlying: typeof search.underlying === 'string' ? search.underlying : undefined,
    date: matching(search.date, DAY),
    minute: matching(search.minute, MINUTE),
    source: search.source === 'seconds' ? 'seconds' : undefined,
    seed: wholeUpTo(search.seed, MOST_SEED),
    rule: wholeUpTo(search.rule, Number.MAX_SAFE_INTEGER),
  }
}

export function addressKey({ data, underlying, date, minute, source, seed, rule }: WhatIfAddress) {
  return JSON.stringify([data, underlying, date, minute, source, seed, rule])
}

export function addressOf({ underlying, date, minute, source }: Question, seed?: number, rule?: number): WhatIfAddress {
  return { underlying, date, minute, source: source === 'seconds' ? 'seconds' : undefined, seed, rule }
}

export function sameQuestion(one: Question, other: Question) {
  return addressKey(addressOf(one)) === addressKey(addressOf(other))
}

export function startOf({ date, minute }: Pick<Question, 'date' | 'minute'>) {
  return typedSecond(date, minute)
}
