import { describe, expect, it } from 'vitest'
import { startNote } from '../../../src/pages/runs/rangeNote'
import { rangeStartOf } from '../../../src/pages/runs/rangeStart'
import { defaultRange, spanDates, yearPicked, yearRange, yearState, yearsOffered } from '../../../src/pages/runs/rangeYears'

const NIFTY = '2019-02-15'
const WEEKLY = { date: NIFTY, why: 'weekly' } as const
const CHAIN = { date: '2018-10-10', why: 'chain' } as const
const HELD = ['2018-10-10', '2019-02-14', '2019-02-18', '2020-06-01', '2022-03-01', '2024-01-02', '2026-12-23']
const OFFERED = yearsOffered(HELD, NIFTY)!
const ARCHIVE = { from: '2026-09-01', to: '2026-12-23' }

describe('where a range starts', () => {
  const index = (name: string) => ({ kind: 'index' as const, name })

  it("is the operator's date for NIFTY and SENSEX, whatever chain is held before it", () => {
    expect(rangeStartOf(index('NIFTY'), HELD)).toEqual(WEEKLY)
    expect(rangeStartOf(index('SENSEX'), HELD)).toEqual({ date: '2023-08-07', why: 'weekly' })
    expect(rangeStartOf(index('NIFTY'), [])).toEqual(WEEKLY)
  })

  it('is the first day an option chain is held for every other underlying, and unknown without one', () => {
    for (const name of ['BANKNIFTY', 'FINNIFTY', 'MIDCPNIFTY', 'BANKEX']) {
      expect(rangeStartOf(index(name), HELD.toReversed())).toEqual(CHAIN)
      expect(rangeStartOf(index(name), [])).toBeNull()
    }
    expect(rangeStartOf({ kind: 'stock', name: 'NIFTY' }, ['2021-03-04'])).toEqual({ date: '2021-03-04', why: 'chain' })
  })
})

describe('the years offered', () => {
  it('lists only the years that hold a day, from the weekly start to the last day held', () => {
    expect(OFFERED).toEqual({ all: { from: NIFTY, to: '2026-12-23' }, years: ['2019', '2020', '2022', '2024', '2026'] })
  })

  it('begins at the first day held where the data begins after the weekly start, or no start is known', () => {
    expect(yearsOffered(spanDates(ARCHIVE), NIFTY)).toEqual({ all: ARCHIVE, years: ['2026'] })
    expect(yearsOffered(HELD, null)?.all).toEqual({ from: '2018-10-10', to: '2026-12-23' })
    expect(yearsOffered(HELD, null)?.years[0]).toBe('2018')
  })

  it('offers nothing without a day, or with none from the weekly start on', () => {
    expect(yearsOffered([], NIFTY)).toBeNull()
    expect(yearsOffered(['2018-10-10'], NIFTY)).toBeNull()
  })

  it('gives a span a day in each of its years', () => {
    expect(spanDates({ from: '2025-11-03', to: '2027-02-01' })).toEqual(['2025-11-03', '2026-01-01', '2027-01-01', '2027-02-01'])
    expect(spanDates(null)).toEqual([])
  })

  it('keeps each year inside the data', () => {
    expect(yearRange(OFFERED, '2019')).toEqual({ from: NIFTY, to: '2019-12-31' })
    expect(yearRange(OFFERED, '2022')).toEqual({ from: '2022-01-01', to: '2022-12-31' })
    expect(yearRange(OFFERED, '2026')).toEqual({ from: '2026-01-01', to: '2026-12-23' })
  })
})

describe('a click on a year', () => {
  const year = (each: string) => yearRange(OFFERED, each)

  it('fills both dates with the year while none is chosen, whatever dates stood there', () => {
    expect(yearPicked(null, OFFERED, '2024')).toEqual(year('2024'))
    expect(yearPicked({ from: '2022-03-01', to: '2022-04-01' }, OFFERED, '2024')).toEqual(year('2024'))
    expect(yearPicked({ from: '', to: '2022-04-01' }, OFFERED, '2024')).toEqual(year('2024'))
  })

  it('stretches over a second year, before or after the first', () => {
    expect(yearPicked(year('2022'), OFFERED, '2024')).toEqual({ from: '2022-01-01', to: '2024-12-31' })
    expect(yearPicked(year('2022'), OFFERED, '2019')).toEqual({ from: NIFTY, to: '2022-12-31' })
  })

  it('goes back to one year when several are chosen, and keeps a lone one', () => {
    expect(yearPicked(OFFERED.all, OFFERED, '2024')).toEqual(year('2024'))
    expect(yearPicked(year('2024'), OFFERED, '2024')).toEqual(year('2024'))
  })
})

describe("a year's state", () => {
  const states = (from: string, to: string) => OFFERED.years.map((year) => yearState({ from, to }, OFFERED, year))

  it('is chosen when the dates cover its range and part when they only touch it', () => {
    expect(states('2019-02-15', '2019-12-31')).toEqual(['chosen', 'none', 'none', 'none', 'none'])
    expect(states('2018-01-01', '2022-06-30')).toEqual(['chosen', 'chosen', 'part', 'none', 'none'])
    expect(states('2019-01-01', '2019-01-31')).toEqual(['part', 'none', 'none', 'none', 'none'])
  })

  it('is none while a date is missing or the dates are reversed', () => {
    expect(states('', '2022-06-30')).toEqual(['none', 'none', 'none', 'none', 'none'])
    expect(states('2022-06-30', '2019-01-01')).toEqual(['none', 'none', 'none', 'none', 'none'])
  })
})

describe('the default range', () => {
  it('is everything from the start, and the archive where no start is known or no day was read', () => {
    expect(defaultRange(OFFERED, WEEKLY, ARCHIVE)).toEqual(OFFERED.all)
    expect(defaultRange(yearsOffered(HELD, CHAIN.date), CHAIN, ARCHIVE)).toEqual({ from: '2018-10-10', to: '2026-12-23' })
    expect(defaultRange(yearsOffered(HELD, null), null, ARCHIVE)).toEqual(ARCHIVE)
    expect(defaultRange(yearsOffered(HELD, null), null, null)).toBeNull()
    expect(defaultRange(null, WEEKLY, ARCHIVE)).toEqual(ARCHIVE)
  })
})

describe('the words beside the range', () => {
  const STARTED = { name: 'NIFTY', held: 'minute candles', start: WEEKLY, offered: OFFERED, range: OFFERED.all, isOwn: false }
  const seconds = { ...STARTED, held: 'seconds data', offered: yearsOffered(spanDates(ARCHIVE), NIFTY), range: ARCHIVE }

  it('says why the default starts where it does', () => {
    expect(startNote(STARTED)).toBe("Starts 2019-02-15, where NIFTY's weekly expiries begin.")
    expect(startNote(seconds)).toBe('Starts 2026-09-01, the first day of seconds data.')
  })

  const other = { ...STARTED, name: 'BANKNIFTY', start: CHAIN, offered: yearsOffered(HELD, CHAIN.date) }

  it("names the option chain's first day for every other underlying (UI-26)", () => {
    expect(startNote({ ...other, range: { from: CHAIN.date, to: '2026-12-23' } })).toBe(
      "Starts 2018-10-10, the first day of BANKNIFTY's option chain in minute candles.",
    )
    expect(startNote({ ...other, range: { from: '2020-06-01', to: '2026-12-23' } })).toBe('Starts 2020-06-01, the first day of minute candles.')
    expect(startNote({ ...other, isOwn: true, range: { from: '2017-01-02', to: '2026-12-23' } })).toBe(
      'Your own dates: the test uses exactly these.',
    )
  })

  it('says there is no option chain to start from where the data holds none', () => {
    const none = { ...other, name: 'TCS', start: null, offered: yearsOffered(HELD, null) }
    expect(startNote({ ...none, range: ARCHIVE })).toBe(
      'Starts 2026-09-01, the first day of seconds data: minute candles hold no option chain of TCS to start from, so choose a year or All for more.',
    )
    expect(startNote({ ...none, range: null })).toBe(
      'No start date: minute candles hold no option chain of TCS to start from. Choose a year, All or your own dates.',
    )
  })

  it("says the user's own dates are the ones used, and when they start before the weekly expiries", () => {
    const own = { ...STARTED, isOwn: true }
    expect(startNote({ ...own, range: { from: '2024-01-01', to: '2024-12-31' } })).toBe('Your own dates: the test uses exactly these.')
    expect(startNote({ ...own, range: { from: '2018-11-01', to: '2024-12-31' } })).toBe(
      "Your own dates, from before 2019-02-15, where NIFTY's weekly expiries begin: those days may have monthly expiries only. The test uses exactly these.",
    )
    expect(startNote({ ...own, range: { from: '', to: '2024-12-31' } })).toBeNull()
  })
})
