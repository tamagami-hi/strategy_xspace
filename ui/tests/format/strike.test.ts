import { describe, expect, it } from 'vitest'
import { strikeText } from '../../src/format/strike'

describe('strikeText', () => {
  it('is a strike as a person reads it: rupees grouped the Indian way, paise only when it has them, and no sign of rupees', () => {
    expect(strikeText(2_500_000)).toBe('25,000')
    expect(strikeText(8_200_000)).toBe('82,000')
    expect(strikeText(10_000_000)).toBe('1,00,000')
    expect(strikeText(252_250)).toBe('2,522.5')
    expect(strikeText(252_225)).toBe('2,522.25')
  })
})
