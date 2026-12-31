import { describe, expect, it } from 'vitest'
import type { BandAfter, StraddleBand } from '../../src/api/types/whatif'
import { bandText, bandWarning } from '../../src/whatif/straddleBand'

const WATCH = { since: '2026-09-01', days: 0, closed_outside: 0 }
const WARNS: BandAfter = { day: '2027-03-02', counted: 20, inside: 12, warns: true }
const AFTER: readonly BandAfter[] = [
  { day: '2027-01-04', counted: 1, inside: 1, warns: false },
  { day: '2027-01-05', counted: 2, inside: 1, warns: false },
  { day: '2027-03-01', counted: 20, inside: 14, warns: false },
  WARNS,
  { day: '2027-03-08', counted: 20, inside: 14, warns: false },
]

function offer(changed: Partial<StraddleBand> = {}) {
  return { watch: { ...WATCH, straddle_band: { last_days: 20, after_each_day: AFTER, ...changed } } }
}

function on(day: string, days_left = 0) {
  return { day, days_left }
}

describe('the line that warns of the band of the straddle', () => {
  it('reads the days before the one on the screen, and not that day itself nor a later one', () => {
    const warned = (day: string) => bandWarning(offer(), on(day)) !== null
    expect(['2027-03-01', '2027-03-02', '2027-03-03', '2027-03-08', '2027-03-09'].map(warned)).toEqual([false, false, true, true, false])
  })

  it('stands on a day with 0 or 1 day left alone', () => {
    const warned = (left: number) => bandWarning(offer(), on('2027-03-03', left)) !== null
    expect([0, 1, 2, 5].map(warned)).toEqual([true, true, false, false])
  })

  it('counts the days that missed and says what that means, in short and whole', () => {
    const warning = bandWarning(offer(), on('2027-03-03'))
    expect(`${warning?.head}${warning?.rest}`).toBe('Careful: the straddle left its band on 8 of the last 20 days')
    expect(warning?.whole).toBe(
      'Careful: on 8 of the last 20 days with 0 or 1 day left, the straddle stood outside its band an hour later. The bands may be too narrow or too high just now.',
    )
  })

  it('takes the word of the answer on when to warn and has no number of its own', () => {
    const after_each_day = [{ ...WARNS, inside: 19 }]
    expect(bandWarning(offer({ after_each_day }), on('2027-03-03'))?.rest).toContain('1 of the last 20')
    expect(bandWarning(offer({ after_each_day: [{ ...WARNS, warns: false }] }), on('2027-03-03'))).toBeNull()
  })

  it('is not there where nothing is counted, nothing could be read or the server does not count yet', () => {
    expect(bandWarning(offer({ after_each_day: [] }), on('2027-03-03'))).toBeNull()
    expect(bandWarning(offer({ after_each_day: [], reason: 'not_judged_yet' }), on('2027-03-03'))).toBeNull()
    expect(bandWarning({ watch: WATCH }, on('2027-03-03'))).toBeNull()
  })
})

describe('what Basis says of the band', () => {
  it('is how many days are counted, until there are twenty', () => {
    expect(bandText(offer(), on('2023-03-15'))).toBe("The straddle's band: 0 of 20 days counted so far.")
    expect(bandText(offer(), on('2027-01-06'))).toBe("The straddle's band: 2 of 20 days counted so far.")
  })

  it('is then how often it held', () => {
    expect(bandText(offer(), on('2027-03-09'))).toBe('The straddle stood inside its band an hour later on 14 of the last 20 days with 0 or 1 day left.')
  })

  it('is why it is not known, and nothing where the server does not count yet', () => {
    expect(bandText(offer({ after_each_day: [], reason: 'not_judged_yet' }), on('2027-03-09'))).toBe(
      "How the straddle's band did lately is not known: the file with its days could not be read.",
    )
    expect(bandText({ watch: WATCH }, on('2027-03-09'))).toBeNull()
  })
})
