import { describe, expect, it } from 'vitest'
import { istDate, istDateTime, istSeconds, istTime } from '../../src/format/time'

const CLOSE_1540 = Date.UTC(2026, 9, 30, 10, 10, 5)

describe('IST times', () => {
  it('reads a Unix ms time as India Standard Time', () => {
    expect(istTime(CLOSE_1540)).toBe('15:40')
    expect(istSeconds(CLOSE_1540)).toBe('15:40:05')
    expect(istDate(CLOSE_1540)).toBe('2026-10-30')
    expect(istDateTime(CLOSE_1540)).toBe('2026-10-30 15:40')
  })

  it('takes the date of the Indian day, not the UTC one', () => {
    expect(istDate(Date.UTC(2026, 9, 30, 20, 0))).toBe('2026-10-31')
  })
})
