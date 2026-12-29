import { describe, expect, it } from 'vitest'
import type { AddedLine } from '../../../src/api/types/whatif'
import { type LineDraft, type LineSpan, firstDraft, lineOf, namedDays } from '../../../src/whatif/lines/added'
import { addedWords } from '../../../src/whatif/lines/words'
import { OFFER, SETTING } from '../answers'

const SPAN = { day: SETTING.day, after_ts: SETTING.minute_ts, closes_ts: SETTING.closes_ts, index_paise: 2_000_455 }
const DRAFT = firstDraft(SPAN)

function made(change: Partial<LineDraft>, span: Partial<LineSpan> = {}) {
  return lineOf({ ...DRAFT, ...change }, { ...SPAN, ...span })
}

function words(line: AddedLine) {
  return addedWords(line, OFFER.named_days)
}

describe('the four kinds of an added line', () => {
  it('makes each kind as the engine reads it', () => {
    expect(made({ kind: 'ordinary', which: '3' })).toEqual({ line: { kind: 'ordinary', which: 3 } })
    expect(made({ kind: 'target', level: '20050', at: '15:20' })).toEqual({
      line: { kind: 'target', level_paise: 2_005_000, at_ts: 1678873800000 },
    })
    expect(made({ kind: 'move', percent: '-5' })).toEqual({ line: { kind: 'move', percent: -5 } })
    expect(made({ kind: 'day', date: '2020-03-23', sized: true, gap: false })).toEqual({
      line: { kind: 'day', date: '2020-03-23', sized: true, gap: false },
    })
  })

  it('says each in words', () => {
    expect([1, 3, 5, 7, 9].map((which) => words({ kind: 'ordinary', which }))).toEqual([
      'an ordinary day that falls clearly',
      'an ordinary day that falls a little',
      'an ordinary day that stays',
      'an ordinary day that rises a little',
      'an ordinary day that rises clearly',
    ])
    expect(words({ kind: 'target', level_paise: 2_512_700, at_ts: 1678873800000 })).toBe('reaches 25,127 by 15:20')
    expect(words({ kind: 'move', percent: -3 })).toBe('falls 3% by the close')
    expect(words({ kind: 'move', percent: 1.5 })).toBe('rises 1.5% by the close')
    expect(words({ kind: 'day', date: '2020-03-23', sized: true, gap: true })).toBe(
      'as on 23 March 2020 (the market halted), sized to today by India VIX, its opening gap first',
    )
    expect(words({ kind: 'day', date: '2022-02-24', sized: false, gap: false })).toBe('as on 24 February 2022, at its own size')
  })

  it('asks for a level, and for a minute after the picture and not after the close', () => {
    expect(made({ kind: 'target', level: '', at: '15:20' })).toEqual({ problem: 'Give the level the index is to reach.', field: 'level' })
    expect(made({ kind: 'target', level: '0', at: '15:20' })).toEqual({ problem: 'Give the level the index is to reach.', field: 'level' })
    const late = { problem: 'Choose a minute from 15:01 to 15:30.', field: 'at' }
    expect(made({ kind: 'target', level: '20050', at: '15:00' })).toEqual(late)
    expect(made({ kind: 'target', level: '20050', at: '15:31' })).toEqual(late)
    expect(made({ kind: 'target', level: '20050', at: '' })).toEqual(late)
    expect(made({ kind: 'target', level: '20050', at: '15:01' })).toHaveProperty('line')
    expect(made({ kind: 'target', level: '20050', at: '15:30' })).toHaveProperty('line')
  })

  it('takes a target by points above or below the present price', () => {
    const target = { kind: 'target', at: '15:20' } as const
    const at = (paise: number) => ({ line: { kind: 'target', level_paise: paise, at_ts: 1678873800000 } })
    expect(made({ ...target, by: 'above', level: '120' })).toEqual(at(2_012_455))
    expect(made({ ...target, by: 'below', level: '80.5' })).toEqual(at(1_992_405))
    expect(made({ ...target, by: undefined, level: '20050' })).toEqual(at(2_005_000))
    expect(made({ ...target, by: 'below', level: '' })).toEqual({ problem: 'Give how many points below the present price.', field: 'level' })
    expect(made({ ...target, by: 'above', level: '-5' })).toEqual({ problem: 'Give how many points above the present price.', field: 'level' })
    expect(made({ ...target, by: 'below', level: '20005' })).toEqual({ problem: 'That many points below lies under zero.', field: 'level' })
    expect(made({ ...target, by: 'above', level: '120' }, { index_paise: null })).toEqual({
      problem: 'The index has no price at this minute, so points cannot be counted from it. Give a level.',
      field: 'level',
    })
  })

  it('asks for a named day where none is chosen', () => {
    expect(made({ kind: 'day', date: '' })).toEqual({ problem: 'Choose a named day.', field: 'date' })
  })
})

describe('the named days', () => {
  it('offers a day before the start, and says why each other one is not offered', () => {
    const named = [
      { day: '2020-03-23', words: 'the market halted' },
      { day: '2023-03-15', words: 'made up, the day itself' },
      { day: '2025-04-07', words: 'made up, a later day' },
      { day: '2022-06-04', words: 'made up, a locked day', reason: 'locked' as const },
    ]
    expect(namedDays(named, '2023-03-15')).toEqual({
      offered: [named[0]],
      kept: [
        { day: '2023-03-15', words: 'made up, the day itself', why: 'this is the day itself' },
        { day: '2025-04-07', words: 'made up, a later day', why: 'it came after this day, so nothing of it was known yet' },
        { day: '2022-06-04', words: 'made up, a locked day', why: 'kept unseen until the tool has been tested on it' },
      ],
    })
  })
})
