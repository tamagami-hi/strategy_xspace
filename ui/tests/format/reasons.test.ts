import { describe, expect, it } from 'vitest'
import { readableDetail } from '../../src/format/detail'
import { reasonName } from '../../src/format/reasons'
import { EXIT_REASONS } from '../../src/results/tradeFilters'

describe("why a fill was made", () => {
  it('reads in words', () => {
    expect(reasonName('stop_loss')).toBe('stop loss')
    expect(reasonName('time_exit')).toBe('exit time')
    expect(reasonName('overall_sl')).toBe('overall stop loss')
    expect(reasonName('signal')).toBe('exit condition')
    expect(reasonName('some_later_reason')).toBe('some later reason')
  })

  it('names a cancelled entry and offers it as an exit reason to filter by', () => {
    expect(reasonName('entry_cancelled')).toBe('entry cancelled')
    expect(EXIT_REASONS).toContain('entry_cancelled')
  })

  it('holds no code in any exit reason the trades can be filtered by', () => {
    expect(EXIT_REASONS.map(reasonName).filter((name) => name.includes('_'))).toEqual([])
  })

  it('reads in words in an event, whose other words stay as they are', () => {
    expect(readableDetail({ quantity: 65, reason: 'stop_loss', side: 'sell' })).toBe('quantity 65; reason stop loss; side sell')
    expect(readableDetail({ on: 'stop_loss' })).toBe('on stop loss')
    expect(readableDetail({ leg: 'ce_short' })).toBe('leg ce_short')
  })
})
