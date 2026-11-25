import { describe, expect, it } from 'vitest'
import { shortName } from '../../src/replay/instrumentLabel'
import { CE, FUTURE, INDEX, option } from './fixtures'

describe('shortName', () => {
  it('is an option by its strike and side, and anything else by its name', () => {
    expect(shortName(CE)).toBe('NIFTY 25,000 CE')
    expect(shortName(option(5, 252_250, 'PE'))).toBe('NIFTY 2,522.5 PE')
    expect(shortName(FUTURE)).toBe('NIFTY future 2026-11-24')
    expect(shortName(INDEX)).toBe('NIFTY spot')
  })

  it('is nothing while it is read, and says so when it could not be', () => {
    expect(shortName(undefined)).toBe('')
    expect(shortName(null)).toBe('an unknown instrument')
  })
})
