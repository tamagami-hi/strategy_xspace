import { describe, expect, it } from 'vitest'
import { regimeName } from '../../src/format/regimes'

describe('a regime named in words', () => {
  it.each([
    ['vix_bucket', 'VIX bucket'],
    ['realised_vol_tercile', 'Realised volatility'],
    ['trend', 'Trend'],
    ['gap', 'Opening gap'],
  ])('%s reads %s', (kind, name) => {
    expect(regimeName(kind)).toBe(name)
  })

  it('keeps a kind it does not know', () => {
    expect(regimeName('new_kind')).toBe('new_kind')
  })
})
