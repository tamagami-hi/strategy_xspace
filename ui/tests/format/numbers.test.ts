import { describe, expect, it } from 'vitest'
import { percentOfPpb, vixText } from '../../src/format/numbers'

describe('numbers at the edge', () => {
  it('writes parts per billion as a percentage without float noise', () => {
    expect(percentOfPpb(5_000_000)).toBe('0.5')
    expect(percentOfPpb(15_000_000)).toBe('1.5')
    expect(percentOfPpb(1)).toBe('0.0000001')
    expect(percentOfPpb(0)).toBe('0')
  })

  it('writes VIX from its hundredths', () => {
    expect(vixText(1400)).toBe('14.00')
    expect(vixText(1234)).toBe('12.34')
  })
})
