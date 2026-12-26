import { describe, expect, it } from 'vitest'
import { addressOf, readAddress, sameQuestion, startOf } from '../../src/whatif/address'

const QUESTION = { underlying: 'NIFTY', date: '2021-02-01', minute: '09:45', source: 'candles' } as const

describe('the address of a picture', () => {
  it('goes round with its seed and its rule, and names the data only when it is by the second', () => {
    expect(readAddress({ ...addressOf(QUESTION, 417, 1) })).toEqual({ underlying: 'NIFTY', date: '2021-02-01', minute: '09:45', seed: 417, rule: 1 })
    expect(addressOf({ ...QUESTION, source: 'seconds' }).source).toBe('seconds')
    expect(readAddress({ ...addressOf({ ...QUESTION, source: 'seconds' }) }).source).toBe('seconds')
  })

  it('takes no word it cannot read', () => {
    const none = { underlying: undefined, date: undefined, minute: undefined, source: undefined, seed: undefined, rule: undefined }
    expect(readAddress({ underlying: 7, date: '1 February', minute: '25:00', source: 'candles', seed: -1, rule: 1.5 })).toEqual(none)
    expect(readAddress({ seed: 4_294_967_296, minute: '9:45' })).toEqual(none)
    expect(readAddress({ seed: 4_294_967_295, minute: '15:29' })).toMatchObject({ seed: 4_294_967_295, minute: '15:29' })
  })

  it('knows the same question whatever its seed, and the start in Indian time', () => {
    expect(sameQuestion(QUESTION, { ...QUESTION })).toBe(true)
    expect(sameQuestion(QUESTION, { ...QUESTION, source: 'seconds' })).toBe(false)
    expect(sameQuestion(QUESTION, { ...QUESTION, minute: '09:46' })).toBe(false)
    expect(startOf(QUESTION)).toBe(Date.UTC(2021, 1, 1, 4, 15))
  })
})
