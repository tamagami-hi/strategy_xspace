import { beforeEach, describe, expect, it } from 'vitest'
import { rememberStart, rememberSwitches, rememberView, rememberedStart, rememberedSwitches, rememberedView } from '../../src/whatif/remembered'
import { FIRST_SWITCHES } from '../../src/whatif/switches'

const KEY = 'strategyspace.whatif'
const CANDLES = { width: 60, style: 'candles' } as const
const FIVES = { width: 300, style: 'line' } as const
const SPOT = { kind: 'spot', look: CANDLES }

function kept(value: unknown) {
  localStorage.setItem(KEY, JSON.stringify(value))
}

function charts() {
  return rememberedView().charts.map(({ content, look }) => ({ ...content, look }))
}

beforeEach(() => localStorage.clear())

describe('the view remembered in the browser', () => {
  it('opens with the spot above the at-the-money straddle, and its IV as the first small chart', () => {
    expect(rememberedView().layout).toBe('rows')
    expect(charts().map((each) => each.kind)).toEqual(['spot', 'atm_straddle', 'atm_iv'])
  })

  it('reads back the layout and the list, with looks and distances and no strike', () => {
    rememberView({
      layout: 'four',
      charts: [
        { id: 'a', content: { kind: 'pe', steps: -4 }, look: FIVES },
        { id: 'b', content: { kind: 'spot' }, look: CANDLES },
      ],
    })
    expect(rememberedView()).toMatchObject({ layout: 'four' })
    expect(charts()).toEqual([{ kind: 'pe', steps: -4, look: FIVES }, SPOT])
    expect(localStorage.getItem(KEY)).not.toMatch(/strike|paise|"id"/)
  })

  it('knows no place of the line between the two sides, also not one of an earlier page', () => {
    kept({ layout: 'four', bigShare: 65 })
    expect(Object.keys(rememberedView()).sort()).toEqual(['charts', 'layout'])
  })

  it('leaves out an entry it does not know and keeps the rest', () => {
    kept({
      layout: 'nine',
      charts: [
        { kind: 'atm_iv', look: FIVES },
        { kind: 'smile_of_tomorrow', look: CANDLES },
        { kind: 'pe', look: CANDLES },
        { kind: 'pe', steps: 1.5, look: CANDLES },
        null,
        { kind: 'spot', look: FIVES },
        { kind: 'ce', steps: 2, look: { width: 7, style: 'smoke' } },
      ],
    })
    expect(rememberedView()).toMatchObject({ layout: 'rows' })
    expect(charts()).toEqual([
      { kind: 'atm_iv', look: FIVES },
      { kind: 'spot', look: FIVES },
      { kind: 'ce', steps: 2, look: CANDLES },
    ])
  })

  it('has the spot exactly once, whatever was kept', () => {
    kept({ charts: [] })
    expect(charts()).toEqual([SPOT])
    kept({ charts: [{ kind: 'vix', look: CANDLES }] })
    expect(charts().map((each) => each.kind)).toEqual(['spot', 'vix'])
    kept({ charts: [{ kind: 'vix', look: CANDLES }, { kind: 'spot', look: FIVES }, { kind: 'spot', look: CANDLES }] })
    expect(charts()).toEqual([{ kind: 'vix', look: CANDLES }, { kind: 'spot', look: FIVES }])
  })

  it('does not take the layout of one large and two small, which this page has not', () => {
    kept({ layout: 'three' })
    expect(rememberedView().layout).toBe('rows')
  })

  it('starts afresh from what it cannot read', () => {
    localStorage.setItem(KEY, '{')
    expect(charts()).toHaveLength(3)
    kept({ charts: 'none' })
    expect(charts()).toHaveLength(3)
  })

  it('names every chart apart, also two of the same contract', () => {
    kept({ charts: [{ kind: 'vix', look: CANDLES }, { kind: 'vix', look: CANDLES }] })
    expect(new Set(rememberedView().charts.map((each) => each.id)).size).toBe(3)
  })
})

describe('the switches and the last start', () => {
  it('are kept beside the view, and what stays off at every visit is the whole real day, the first cloud and the trace', () => {
    rememberView({ layout: 'one', charts: [] })
    rememberSwitches({ cloud: false, outline: true, trace: true, closest: false, pivots: true, realDay: true })
    rememberStart({ underlying: 'NIFTY', date: '2021-02-01', minute: '09:45', seed: 4, rule: 1 })
    expect(rememberedSwitches()).toEqual({ cloud: false, outline: false, trace: false, closest: false, pivots: true, realDay: false })
    expect(rememberedStart()).toEqual({ underlying: 'NIFTY', date: '2021-02-01', minute: '09:45', seed: 4, rule: 1 })
    expect(rememberedView().layout).toBe('one')
  })

  it('take the first setting for a switch they cannot read, and no start for none', () => {
    kept({ switches: { cloud: 'yes', trace: false, realDay: true }, last: 7 })
    expect(rememberedSwitches()).toEqual({ ...FIRST_SWITCHES, trace: false })
    expect(rememberedStart()).toBeNull()
  })
})
