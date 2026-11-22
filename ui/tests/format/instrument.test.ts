import { describe, expect, it } from 'vitest'
import { instrumentName } from '../../src/format/instrument'
import { readableDetail } from '../../src/format/detail'

const NONE = { underlying: 'NIFTY', expiry: null, strike_paise: null, option_type: null }

describe('instrumentName', () => {
  it('names an option, a future, a stock and a spot as a person reads them, never by registry number', () => {
    expect(instrumentName({ kind: 'OPT', underlying: 'NIFTY', expiry: '2026-11-03', strike_paise: 2_420_000, option_type: 'CE' })).toBe(
      'NIFTY ₹24,200.00 CE 2026-11-03',
    )
    expect(instrumentName({ ...NONE, kind: 'FUT', expiry: '2026-11-25' })).toBe('NIFTY future 2026-11-25')
    expect(instrumentName({ ...NONE, kind: 'FUT' })).toBe('NIFTY future')
    expect(instrumentName({ ...NONE, kind: 'EQ', underlying: 'RELIANCE' })).toBe('RELIANCE shares')
    expect(instrumentName({ ...NONE, kind: 'IDX' })).toBe('NIFTY spot')
    expect(instrumentName({ ...NONE, kind: 'IDX', underlying: null })).toBe('an instrument spot')
  })
})

describe('readableDetail', () => {
  it('writes a detail in words, leaving out internal ids, and keeps plain text as it is', () => {
    expect(readableDetail('no second within 60 s')).toBe('no second within 60 s')
    expect(readableDetail(null)).toBe('')
    expect(readableDetail({ reason: 'entry', run_id: '01a204ad-d3fe-764b-9e22-b1191ca82797', was: null })).toBe('reason entry; was none')
    expect(readableDetail([1, 'a'])).toBe('1, a')
  })
})
