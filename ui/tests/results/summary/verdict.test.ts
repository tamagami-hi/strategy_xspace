import { describe, expect, it } from 'vitest'
import { verdictOf } from '../../../src/results/summary/verdict'
import { CAPITAL, RANGE, paise, straddle } from './made'

function said(extra: Record<string, unknown> = {}, labels: string[] = [], capital: number | null = CAPITAL) {
  return verdictOf(straddle(extra, labels), capital, RANGE)
}

describe('the sentence the first page opens on', () => {
  it('says what the run made, the share of the capital and over how long', () => {
    expect(said().line).toBe('It made ₹54,532 after all costs, which is 18.2% on ₹3,00,000 in 7 months.')
  })

  it('says a loss as a loss, with no minus sign to miss', () => {
    expect(said({ net_pnl: paise(-346_903) }).line).toBe(
      'It lost ₹3,469 after all costs, which is 1.2% of ₹3,00,000 in 7 months.',
    )
  })

  it('never says all costs when the brokerage is not in them', () => {
    expect(said({}, ['excl. brokerage']).line).toContain('after charges but before brokerage')
    expect(said({}, ['brokerage at least: no freeze quantity in force']).line).toContain('at most ₹54,532')
  })

  it('says that no slippage percentage is set', () => {
    expect(said({}, ['slippage % not set']).line).toContain('after charges, with no slippage percentage set')
  })

  it('leaves the share out when the run has no capital', () => {
    expect(said({}, [], null).line).toBe('It made ₹54,532 after all costs in 7 months.')
  })

  it('names an unknown profit as unknown', () => {
    expect(said({ net_pnl: paise(null) })).toEqual({ line: 'The net profit of this view is unknown.', notes: [] })
  })
})

describe('the notes under the sentence', () => {
  it('says how much rests on the best day and what is left without it', () => {
    expect(said().notes[0]).toBe(
      'The best day, 14 July, made 60% of it. Without that day the profit is ₹21,710.',
    )
  })

  it('says when the best day is all that made the profit', () => {
    const notes = said({ best_day: paise(6_000_000, 141, { date: '2026-07-14' }) }).notes
    expect(notes[0]).toBe('The best day, 14 July, made more than all of it. Without that day it lost ₹5,468.')
  })

  it('names the worst day of a losing run instead', () => {
    expect(said({ net_pnl: paise(-346_903) }).notes[0]).toBe('The worst day, 5 January, lost ₹7,252.')
  })

  it('says how many days are tested and how many are needed', () => {
    expect(said().notes[1]).toBe('Too early to be sure: 141 days tested, about 199 are needed.')
    const enough = said({ min_trl: { value: 90.2, n: 141, unit: 'days' } }).notes[1]
    expect(enough).toBe('Enough days for this Sharpe ratio: 141 tested, about 91 were needed.')
  })

  it('says that no number of days proves a Sharpe ratio at or below zero', () => {
    const flat = said({ sharpe: { value: -0.4, n: 141, unit: 'number' }, min_trl: { value: null, n: 141, unit: 'days' } })
    expect(flat.notes[1]).toBe('The Sharpe ratio is not above zero, so more days alone would not prove it.')
  })

  it('claims nothing about the days when the run gives no such figure', () => {
    expect(said({ min_trl: undefined, sharpe: undefined }).notes).toHaveLength(1)
  })
})
