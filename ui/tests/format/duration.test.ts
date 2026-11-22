import { describe, expect, it } from 'vitest'
import { spanText } from '../../src/format/duration'

describe('spanText', () => {
  it('writes a span of seconds rounded to whole seconds, in hours and minutes, minutes and seconds, or seconds', () => {
    expect(spanText(16114.615384615385)).toBe('4 h 29 min')
    expect(spanText(725.4)).toBe('12 min 05 s')
    expect(spanText(35.5)).toBe('36 s')
    expect(spanText(0)).toBe('0 s')
  })

  it('rounds the minutes of a span over an hour, never cutting them', () => {
    expect(spanText(3659)).toBe('1 h 01 min')
    expect(spanText(3629)).toBe('1 h 00 min')
    expect(spanText(7170)).toBe('2 h 00 min')
    expect(spanText(3599)).toBe('59 min 59 s')
  })
})
