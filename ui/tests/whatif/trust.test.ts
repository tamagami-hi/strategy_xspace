import { describe, expect, it } from 'vitest'
import { trustOf } from '../../src/whatif/trust'

describe('whether a chart may be trusted', () => {
  it.each([
    [null, null, 'spot', null],
    [true, null, 'spot', true],
    [true, null, 'pe', null],
    [true, true, 'pe', true],
    [null, true, 'atm_iv', null],
    [true, false, 'atm_straddle', false],
    [false, null, 'spot', false],
    [false, true, 'ce', false],
  ] as const)('with the paths %s and the prices %s, for %s, is %s', (paths, prices, kind, trusted) => {
    expect(trustOf({ paths, prices }, { kind })).toBe(trusted)
  })
})
