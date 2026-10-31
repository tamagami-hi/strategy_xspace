import { describe, expect, it } from 'vitest'
import { formatNanoPaise, formatRupees } from '../../src/format/rupees'
import { istTime } from '../../src/format/time'

describe('formatRupees', () => {
  it('groups rupees the Indian way and keeps the paise', () => {
    expect(formatRupees(12345678)).toBe('₹1,23,456.78')
    expect(formatRupees(100000000000)).toBe('₹1,00,00,00,000.00')
    expect(formatRupees(99999)).toBe('₹999.99')
    expect(formatRupees(5)).toBe('₹0.05')
    expect(formatRupees(0)).toBe('₹0.00')
  })

  it('writes a loss with its sign and rounds a fraction of a paisa to the nearest', () => {
    expect(formatRupees(-150)).toBe('-₹1.50')
    expect(formatRupees(-34690300)).toBe('-₹3,46,903.00')
    expect(formatRupees(84225.501)).toBe('₹842.26')
  })

  it('formats nano-paise exactly, rounding half away from zero', () => {
    expect(formatNanoPaise('131685565072344')).toBe('₹1,316.86')
    expect(formatNanoPaise('-1499434927656')).toBe('-₹14.99')
    expect(formatNanoPaise('500000000')).toBe('₹0.01')
    expect(formatNanoPaise('-500000000')).toBe('-₹0.01')
    expect(formatNanoPaise('499999999')).toBe('₹0.00')
  })

  it('reads a time in IST', () => {
    expect(istTime(1792381801000)).toBe('09:20')
  })
})
