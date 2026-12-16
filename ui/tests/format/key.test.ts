import { describe, expect, it } from 'vitest'
import { parseKey } from '../../src/format/key'

const SPANLESS = { first_date: null, last_date: null }

describe('parseKey', () => {
  it('reads every kind of key into its fields', () => {
    expect(parseKey('IDX:NSE:NIFTY')).toEqual({
      key: 'IDX:NSE:NIFTY',
      kind: 'IDX',
      exchange: 'NSE',
      underlying: 'NIFTY',
      expiry: null,
      strike_paise: null,
      option_type: null,
      ...SPANLESS,
    })
    expect(parseKey('IDX:NSE:INDIAVIX')?.underlying).toBe('INDIAVIX')
    expect(parseKey('EQ:NSE:M&M')).toMatchObject({ kind: 'EQ', exchange: 'NSE', underlying: 'M&M', expiry: null })
    expect(parseKey('FUT:NFO:NIFTY:2026-11-27')).toMatchObject({ kind: 'FUT', exchange: 'NFO', underlying: 'NIFTY', expiry: '2026-11-27', strike_paise: null })
    expect(parseKey('OPT:NFO:NIFTY:2026-11-03:2420000:CE')).toEqual({
      key: 'OPT:NFO:NIFTY:2026-11-03:2420000:CE',
      kind: 'OPT',
      exchange: 'NFO',
      underlying: 'NIFTY',
      expiry: '2026-11-03',
      strike_paise: 2_420_000,
      option_type: 'CE',
      ...SPANLESS,
    })
    expect(parseKey('SFUT:BFO:RELIANCE:2026-12-31')).toMatchObject({ kind: 'SFUT', exchange: 'BFO', underlying: 'RELIANCE', expiry: '2026-12-31' })
    expect(parseKey('SOPT:NFO:M&M:2026-12-29:350000:CE')).toMatchObject({
      kind: 'SOPT',
      underlying: 'M&M',
      expiry: '2026-12-29',
      strike_paise: 350_000,
      option_type: 'CE',
    })
    expect(parseKey('SOPT:NFO:BAJAJ-AUTO:2026-12-29:900000:PE')?.underlying).toBe('BAJAJ-AUTO')
  })

  it('gives null for a text that is no key, never the text itself', () => {
    for (const text of [
      '72',
      '',
      'BOND:NSE:X',
      'OPT:NFO:NIFTY:2026-11-03:abc:CE',
      'OPT:NFO:NIFTY:2026-11-03:2420000',
      'OPT:NSE:NIFTY:2026-11-03:2420000:CE',
      'IDX:NFO:NIFTY',
      'FUT:NFO:NIFTY:2026-02-30',
      'IDX:NSE:',
      'IDX:NSE:ABCDEFGHIJKLMNOP',
      'OPT:NFO:NIFTY:2026-11-03:0:CE',
      'OPT:NFO:NIFTY:2026-11-03:2420000:XE',
    ]) {
      expect(parseKey(text), text).toBeNull()
    }
  })
})
