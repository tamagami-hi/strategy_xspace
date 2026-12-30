import { describe, expect, it } from 'vitest'
import { type Card, askedOf, isTyped, nearestStrike, newCard } from '../../../src/whatif/table/cards'
import { NOW } from './answeredTable'

const AT = { replay: 'r1', version: 3, dayTs: NOW }
const CARD = newCard(1, 'straddle', 2_000_000)

function queryOf(more: Partial<Card>) {
  const asked = askedOf({ ...CARD, ...more }, AT)
  if (!('path' in asked)) {
    return asked
  }
  const { pathname, searchParams } = new URL(asked.path, 'http://test')
  expect(pathname).toBe('/api/v1/replays/r1/what-if/table')
  return Object.fromEntries(searchParams)
}

const PLAIN = { contract: 'straddle:2000000', step: '10000', version: '3' }

describe('what a table asks for', () => {
  it('names the option, the distance of the levels and the picture, and nothing that follows the market', () => {
    expect(queryOf({})).toEqual(PLAIN)
    expect(queryOf({ side: 'pe', strike: 1_995_000, step: 5_000 })).toEqual({ contract: 'pe:1995000', step: '5000', version: '3' })
  })

  it('sends each typed figure by itself, in paise, and a time as the minute of that day', () => {
    expect(queryOf({ typed: { index: '19850.5' } })).toEqual({ ...PLAIN, index: '1985050' })
    expect(queryOf({ typed: { price: '210.45', wanted: ' 300 ' } })).toEqual({ ...PLAIN, price: '21045', wanted: '30000' })
    expect(queryOf({ typed: { at: '14:35' } })).toEqual({ ...PLAIN, at: String(Date.parse('2023-03-15T14:35:00+05:30')) })
    expect(queryOf({ typed: { index: '', price: '  ' } })).toEqual(PLAIN)
  })

  it.each([
    ['index', { typed: { index: '-3' } }],
    ['price', { typed: { price: '0' } }],
    ['wanted', { typed: { wanted: '0.01' } }],
    ['at', { typed: { at: '09:15' } }],
    ['at', { typed: { at: '15:30' } }],
    ['percent', { goes: { percent: '0', within: 60 } }],
    ['percent', { goes: { percent: '501', within: 60 } }],
    ['percent', { goes: { percent: '', within: 60 } }],
  ] as const)('asks for nothing with a figure that means nothing: %s of %j', (wrong, more) => {
    expect(queryOf(more)).toEqual({ wrong })
  })

  it('sends a volatility of its own only down the side of time, and the minute only down that of volatility', () => {
    const goes = { percent: '22.5', within: 30 }
    expect(queryOf({ goes, later: 60 })).toEqual({ ...PLAIN, volatility: '0.225', within: '30' })
    expect(queryOf({ goes, later: 60, down: 'volatility' })).toEqual({ ...PLAIN, side: 'volatility', later: '60' })
  })
})

describe('a table', () => {
  it('counts as typed while one of its figures is', () => {
    expect(isTyped(CARD)).toBe(false)
    expect(isTyped({ ...CARD, typed: { price: '' } })).toBe(false)
    expect(isTyped({ ...CARD, typed: { price: '3' } })).toBe(true)
  })

  it('is added at the strike nearest to the index', () => {
    const strikes = [1_990_000, 1_995_000, 2_000_000, 2_005_000]
    expect([1_991_000, 1_997_400, 2_900_000].map((index) => nearestStrike(strikes, index))).toEqual([1_990_000, 1_995_000, 2_005_000])
  })
})
