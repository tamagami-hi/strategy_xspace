import { beforeEach, describe, expect, it } from 'vitest'
import { rememberCharts, rememberedCharts } from '../../src/whatif/remembered'

const KEY = 'strategyspace.whatif'
const CANDLES = { width: 60, style: 'candles' }
const FIVES = { width: 300, style: 'line' }

function kept(value: unknown) {
  localStorage.setItem(KEY, JSON.stringify(value))
}

function read() {
  return rememberedCharts().map(({ content, look }) => ({ ...content, look }))
}

beforeEach(() => localStorage.clear())

describe('the charts remembered in the browser', () => {
  it('opens with the at-the-money straddle and the at-the-money IV', () => {
    expect(read()).toEqual([
      { kind: 'atm_straddle', look: CANDLES },
      { kind: 'atm_iv', look: CANDLES },
    ])
  })

  it('writes the list and reads it back, each chart with its look and its distance', () => {
    rememberCharts([
      { id: 'a', content: { kind: 'pe', steps: -4 }, look: { width: 300, style: 'line' } },
      { id: 'b', content: { kind: 'vix' }, look: { width: 60, style: 'candles' } },
    ])
    expect(read()).toEqual([
      { kind: 'pe', steps: -4, look: FIVES },
      { kind: 'vix', look: CANDLES },
    ])
    expect(localStorage.getItem(KEY)).not.toMatch(/strike|paise|"id"/)
  })

  it('leaves out an entry it does not know and keeps the rest', () => {
    kept({
      charts: [
        { kind: 'atm_iv', look: FIVES },
        { kind: 'smile_of_tomorrow', look: CANDLES },
        { kind: 'pe', look: CANDLES },
        { kind: 'pe', steps: 1.5, look: CANDLES },
        null,
        { kind: 'ce', steps: 2, look: { width: 7, style: 'smoke' } },
      ],
    })
    expect(read()).toEqual([
      { kind: 'atm_iv', look: FIVES },
      { kind: 'ce', steps: 2, look: CANDLES },
    ])
  })

  it('keeps a list that was emptied empty, and starts afresh from one it cannot read', () => {
    rememberCharts([])
    expect(read()).toEqual([])
    localStorage.setItem(KEY, '{')
    expect(read()).toHaveLength(2)
    kept({ charts: 'none' })
    expect(read()).toHaveLength(2)
  })

  it('names every chart apart, also two of the same contract', () => {
    kept({ charts: [{ kind: 'vix', look: CANDLES }, { kind: 'vix', look: CANDLES }] })
    const ids = rememberedCharts().map((each) => each.id)
    expect(new Set(ids).size).toBe(2)
  })
})
