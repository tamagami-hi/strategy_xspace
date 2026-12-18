import { describe, expect, it } from 'vitest'
import { dataGroups, isHybrid } from '../../../src/pages/runs/dataGroups'

function titles(...args: Parameters<typeof dataGroups>) {
  return dataGroups(...args).map((group) => `${group.side}: ${group.title}`)
}

describe('the groups each data type shows', () => {
  it('shows one group for one type, none before a type can be chosen', () => {
    expect(titles('seconds', false)).toEqual(['seconds: Per second'])
    expect(titles('minutes', false)).toEqual(['minutes: On minute candles'])
    expect(titles(null, false)).toEqual([])
  })

  it('heads the chosen type and the days the other fills, the chosen type first', () => {
    expect(titles('seconds', true)).toEqual([
      'seconds: Per second: the days the archive holds',
      'minutes: On minute candles: the days only the candles hold',
    ])
    expect(titles('minutes', true)).toEqual([
      'minutes: On minute candles: the days the candles hold',
      'seconds: Per second: the days only the archive holds',
    ])
  })

  it('heads both runs of Both by their days', () => {
    expect(titles('both', false)).toEqual([
      'seconds: The seconds run: the days the archive holds',
      'minutes: The minutes run: the days the candles hold',
    ])
  })

  it('runs the other type only when asked, both sources hold the range, and one type is chosen', () => {
    expect(isHybrid('seconds', true, true)).toBe(true)
    expect(isHybrid('seconds', true, false)).toBe(false)
    expect(isHybrid('seconds', false, true)).toBe(false)
    expect(isHybrid('both', true, true)).toBe(false)
    expect(isHybrid('minutes', true, undefined)).toBe(false)
  })
})
