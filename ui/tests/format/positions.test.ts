import { describe, expect, it } from 'vitest'
import { BY_LEG_NOTE, BY_POSITION_NOTE, countedNote, tradeUnit, tradesText } from '../../src/format/positions'

const count = (value: number | null) => ({ value, n: value ?? 0, unit: 'count' })

describe('a run counted by position or by leg', () => {
  it('reads positions with their legs beside', () => {
    const counted = { trades: count(70), legs: count(140), trades_counted: 'positions' as const }
    expect(tradeUnit(counted)).toBe('positions')
    expect(tradesText(counted)).toBe('70 positions, 140 legs')
    expect(countedNote('positions')).toBe(BY_POSITION_NOTE)
  })

  it('reads a run kept before positions as legs and says so', () => {
    const kept: { trades: ReturnType<typeof count>; trades_counted?: 'legs' | 'positions' } = { trades: count(140) }
    expect(tradeUnit(kept)).toBe('legs')
    expect(tradesText(kept)).toBe('140 legs')
    expect(countedNote('legs')).toBe(BY_LEG_NOTE)
    expect(tradeUnit(null)).toBe('legs')
  })

  it('says one position and one leg in the singular, and an unknown count as unknown', () => {
    expect(tradesText({ trades: count(1), legs: count(1), trades_counted: 'positions' })).toBe('1 position, 1 leg')
    expect(tradesText({ trades: count(null), trades_counted: 'positions' })).toBe('unknown positions')
  })
})
