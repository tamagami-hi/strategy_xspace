import { describe, expect, it } from 'vitest'
import { spanText } from '../../src/format/duration'

describe('spanText', () => {
  it('writes a span of seconds rounded to whole seconds, in hours and minutes, minutes and seconds, or seconds', () => {
    expect(spanText(16114.615384615385)).toBe('4 h 28 min')
    expect(spanText(725.4)).toBe('12 min 05 s')
    expect(spanText(35.5)).toBe('36 s')
    expect(spanText(0)).toBe('0 s')
  })
})
