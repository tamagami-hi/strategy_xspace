import { describe, expect, it } from 'vitest'
import { cellText, countsWith, madeOf, neededText, priceToSee, refusedText, roomOf, columnName, signedText, toneOf, pointsText } from '../../../src/whatif/table/tableWords'
import { MINUTE, NOW, OF_NOW, SETTLEMENT, TABLE, rowOf } from './answeredTable'

const CELL = { paise: 14_735, worth: 16_235, units: 50 }

describe('the words of the table', () => {
  it('shows a cell as its worth, its change or what one lot gains, for the buyer and against it for the seller', () => {
    expect((['worth', 'change', 'buyer', 'seller'] as const).map((show) => cellText(show, CELL))).toEqual(['147', '−15', '−750', '+750'])
    expect(cellText('worth', { ...CELL, paise: 1_235 })).toBe('12.4')
    expect(cellText('change', { ...CELL, paise: CELL.worth })).toBe('0')
  })

  it('puts a question mark for what is not known, and for rupees without the size of a lot', () => {
    expect(cellText('worth', { ...CELL, paise: null })).toBe('?')
    expect(cellText('change', { ...CELL, worth: null })).toBe('?')
    expect(cellText('buyer', { ...CELL, units: null })).toBe('?')
    expect(cellText('worth', { ...CELL, units: null })).toBe('147')
  })

  it('deepens the colour with the distance from now, blue below and teal above', () => {
    const tones = [20, 50, 75, 97, 100, 104, 106, 140, 170].map((paise) => toneOf(paise, 100))
    expect(tones).toEqual(['less-3', 'less-2', 'less-1', 'same', 'same', 'same', 'more-1', 'more-2', 'more-3'])
    expect([toneOf(null, 100), toneOf(5, null), toneOf(5, 0)]).toEqual(['none', 'none', 'none'])
  })

  it('gives a sign to what is not nought', () => {
    expect([-1_250, 0, 90, -2].map((paise) => signedText(paise, pointsText))).toEqual(['−12.5', '0', '+0.9', '0'])
  })

  it('names a column by its time, by its volatility or as the end, with the day where it is another one', () => {
    const named = (minutes: number) => columnName(rowOf({ minutes, ts: NOW + minutes * MINUTE }), 1)
    expect([0, 15, 60, 90, 120].map(named)).toEqual([['13:30', 'now'], ['13:45', '15 min'], ['14:30', '1 h'], ['15:00', '1½ h'], ['15:30', '2 h']])
    expect([columnName(SETTLEMENT, 1), columnName(SETTLEMENT, 0)]).toEqual([['End', '16 Mar'], ['End', 'settled']])
    expect(columnName(rowOf({ times: 0.8, iv: 0.1 }), 1)).toEqual(['10.0%', '0.8 times'])
    expect([columnName(rowOf({ times: 1, minutes: 0 }), 1)[1], columnName(rowOf({ times: 1 }), 1)[1]]).toEqual(['as now', 'our rule'])
  })

  it('keeps now, half an hour, an hour and the end in the narrowest column, and one column fewer for rupees', () => {
    const always = (show: 'worth' | 'seller') => [0, 15, 30, 60, 90, 120].filter((minutes) => roomOf(rowOf({ minutes }), show) === undefined)
    expect([always('worth'), always('seller')]).toEqual([[0, 30, 60, 120], [0, 30, 60]])
    const times = (show: 'worth' | 'seller') => [0.8, 0.9, 1, 1.1, 1.25, 1.5, 2].filter((each) => roomOf(rowOf({ times: each, minutes: 0 }), show) === undefined)
    expect([times('worth'), times('seller')]).toEqual([[0.8, 1, 1.25, 1.5, 2], [0.8, 1, 1.5, 2]])
    expect([roomOf(rowOf({ minutes: 90 }), 'worth'), roomOf(rowOf({ minutes: 15 }), 'worth'), roomOf(SETTLEMENT, 'seller')]).toEqual(['wide', 'middle', undefined])
  })

  it('says the level that a price needs, or in two words why there is none', () => {
    const of = (paise: number | null, missing: 'at_every_level' | 'out_of_reach' | 'level_not_good_enough' | null) => neededText({ way: 'below', paise, missing })
    expect([of(1_962_340, null), of(null, 'at_every_level'), of(null, 'out_of_reach'), of(null, 'level_not_good_enough')]).toEqual(['19,623', 'any level', 'too far', '?'])
  })

  it('says what the market counts with, and when it is our rule that counts', () => {
    expect(countsWith(TABLE)).toBe('At 162.40 the market counts with a volatility of 13.1%.')
    const ruled = { ...TABLE, now: { ...TABLE.now, price_is: 'by_the_rule' as const } }
    expect(countsWith({ ...ruled, now: { ...ruled.now, last_trade_paise: null } })).toBe('By our rule it costs 162.40 there, with a volatility of 13.1%.')
    expect(countsWith({ ...ruled, now: { ...ruled.now, last_trade_paise: 500 } })).toBe('Its last trade, 5.00, does not fit the other prices, so the table counts by our rule: it costs 162.40, with a volatility of 13.1%.')
  })

  it.each([
    ['straddle:2000000', 0, 0, '241.55 = 200.00 worth now + 41.55 time value'],
    ['straddle:2000000', 2, 8, '227.10 = 200.00 worth then + 27.10 time value'],
    ['ce:2000000', 0, 0, '241.55 = 0.00 worth now + 241.55 time value'],
    ['ce:1970000', 0, 4, '161.45 = 300.00 worth now − 138.55 time value'],
    ['pe:2000000', 1, 2, '182.40 = 100.00 worth then + 82.40 time value'],
    ['pe:2000000', 0, 6, '178.25 = 0.00 worth now + 178.25 time value'],
  ])('says what the price of a cell is made of: %s, column %i, level %i', (contract, column, level, words) => {
    const answer = { ...TABLE, contract, strike_paise: Number(contract.split(':')[1]) }
    expect(madeOf(answer, TABLE.rows?.[column] ?? OF_NOW, level)).toBe(words)
  })

  it('says it neither of what the option pays at the end nor of a cell that is not known', () => {
    expect(madeOf(TABLE, SETTLEMENT, 0)).toBeNull()
    expect(madeOf(TABLE, rowOf({ paise: [null] }), 0)).toBeNull()
  })

  it('says where the price to see comes from', () => {
    expect(priceToSee(TABLE, false)).toBe('Price to see: its highest since 9:30, at 09:47.')
    expect(priceToSee(TABLE, true)).toBe('Price to see: typed by you.')
    expect(priceToSee({ ...TABLE, highest: null }, false)).toBe('It has no price since 9:30 yet.')
  })

  it('asks for a price where the rule was never measured, and gives every other reason in plain words', () => {
    expect(refusedText('out_of_reach')).toMatch(/3% .* 135 minutes.*Type what the option costs there/)
    expect(refusedText('not_measured_so_far_ahead')).toBe(refusedText('out_of_reach'))
    expect(refusedText('less_than_it_pays_at_once')).toMatch(/no volatility fits/)
    expect(refusedText('no_smile')).toBe('The table is not known: no option around the index traded at this minute.')
  })
})
