import { describe, expect, it } from 'vitest'
import { countText, counted, partOf, unitOf } from '../../src/format/counts'

describe('a count beside its unit', () => {
  it('groups digits the Indian way', () => {
    expect(countText(123456)).toBe('1,23,456')
    expect(counted(1200, 'days')).toBe('1,200 days')
  })

  it('says one of a unit in the singular, and none or many in the plural', () => {
    expect(counted(1, 'days')).toBe('1 day')
    expect(counted(0, 'days')).toBe('0 days')
    expect(counted(2, 'days')).toBe('2 days')
  })

  it('turns the noun of a longer unit, wherever it stands', () => {
    expect(counted(1, 'days traded')).toBe('1 day traded')
    expect(counted(1, 'lots traded')).toBe('1 lot traded')
    expect(counted(1, 'trading days')).toBe('1 trading day')
    expect(counted(1, 'index rows')).toBe('1 index row')
    expect(counted(1, 'source-days')).toBe('1 source-day')
    expect(counted(2, 'days traded')).toBe('2 days traded')
  })

  it('knows the units whose singular is more than a dropped s', () => {
    expect(counted(1, 'losses')).toBe('1 loss')
    expect(counted(1, 'strategies')).toBe('1 strategy')
    expect(counted(2, 'losses')).toBe('2 losses')
  })

  it('says an unknown count is unknown, never a zero', () => {
    expect(counted(null, 'days')).toBe('unknown days')
  })

  it('takes the number of the unit from the whole of a part', () => {
    expect(partOf(0, 1, 'days')).toBe('0 of 1 day')
    expect(partOf(1, 7, 'days')).toBe('1 of 7 days')
    expect(partOf(1000, 1200, 'days')).toBe('1,000 of 1,200 days')
  })

  it('gives the unit alone for a count shown apart from it', () => {
    expect(unitOf(1, 'trials')).toBe('trial')
    expect(unitOf(2, 'trials')).toBe('trials')
  })
})
