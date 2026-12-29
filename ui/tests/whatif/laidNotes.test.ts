import { describe, expect, it } from 'vitest'
import type { WhatIfNote } from '../../src/api/types/whatif'
import type { ChartSource } from '../../src/replay/charts/source'
import { notesOn, otherNotes } from '../../src/whatif/laidNotes'
import { SETTING } from './answers'

const ATM = 2_000_000
const start = (left: number, atTheMoney: number | null = ATM) => ({ days_left: left, strikes: { ...SETTING.strikes, at_the_money_paise: atTheMoney } })
const NOTES: readonly WhatIfNote[] = [
  { about: 'paths', days_left: null, words: 'on the paths' },
  { about: 'straddle', days_left: [0], words: 'on the straddle' },
  { about: 'near_options', days_left: null, words: 'near' },
  { about: 'far_options', days_left: [0, 1], words: 'far' },
]
const OFFER = { notes: NOTES }

describe('the notes laid beside the rule', () => {
  it('stand on the charts they are about', () => {
    const on = (kind: 'ce' | 'pe' | 'straddle', strike: number) => notesOn({ kind, strike }, OFFER, start(0))
    expect(notesOn({ kind: 'spot' }, OFFER, start(0))).toEqual(['on the paths'])
    expect(notesOn({ kind: 'atm_straddle' }, OFFER, start(0))).toEqual(['on the straddle'])
    expect(on('straddle', ATM)).toEqual(['on the straddle'])
    expect(on('ce', ATM + 25_000)).toEqual(['near'])
    expect(on('ce', ATM + 30_000)).toEqual(['far'])
    expect(on('pe', ATM - 30_000)).toEqual(['far'])
    expect(notesOn({ kind: 'vix' }, OFFER, start(0))).toEqual([])
  })

  it('stand there only on days with as many days left, and an option with no index has none', () => {
    expect(notesOn({ kind: 'atm_straddle' }, OFFER, start(1))).toEqual([])
    expect(notesOn({ kind: 'ce', strike: ATM + 40_000 }, OFFER, start(2))).toEqual([])
    expect(notesOn({ kind: 'ce', strike: ATM + 40_000 }, OFFER, start(1, null))).toEqual([])
  })

  it('are listed with what they are about where no chart of the page is, and on which days where they do not hold on all', () => {
    const FAR: ChartSource = { kind: 'ce', strike: ATM + 40_000 }
    expect(otherNotes(OFFER, start(0), [])).toEqual([
      'The paths: on the paths',
      'The straddle, on the expiry day: on the straddle',
      'Options less than 1.5% from the money: near',
      'Options 1.5% from the money or further, on the expiry day: far',
    ])
    expect(otherNotes(OFFER, start(0), [{ kind: 'spot' }, { kind: 'vix' }, FAR])).toEqual([
      'The straddle, on the expiry day: on the straddle',
      'Options less than 1.5% from the money: near',
    ])
    expect(otherNotes(OFFER, start(1), []).at(-1)).toBe('Options 1.5% from the money or further, 1 day before the expiry: far')
    expect(otherNotes(OFFER, start(4), [])).toHaveLength(2)
    expect(otherNotes({ notes: [] }, start(0), [])).toEqual([])
  })
})
