import { cleanup, render, screen, within } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import type { PictureAnswer, WhatIfOffer, WhatIfSetting } from '../../../src/api/types/whatif'
import { BasisPart } from '../../../src/whatif/basis/BasisPart'
import type { WhatIfPartProps } from '../../../src/whatif/part'
import { OFFER, PICTURE, SETTING } from '../answers'
import { MINUTE, OPENS, PROVEN, THREE, partProps } from '../timeAnswers'

function shown(changed: Partial<WhatIfPartProps> = {}) {
  return render(<BasisPart {...partProps(changed)} />)
}

function part(name: string) {
  return screen.getByRole('region', { name })
}

function rowsOf(name: string) {
  return within(part(name))
    .getAllByRole('row')
    .filter((row) => within(row).queryAllByRole('columnheader').length === 0)
    .map((row) => [within(row).getByRole('rowheader').textContent, ...within(row).getAllByRole('cell').map((cell) => cell.textContent)])
}

function offerWith(changed: Partial<WhatIfOffer>) {
  return { offer: { ...OFFER, ...changed } }
}

function settingWith(changed: Partial<WhatIfSetting>) {
  return { setting: { ...SETTING, ...changed } }
}

function pictureWith(changed: Partial<PictureAnswer>) {
  return { picture: { ...PICTURE, ...changed } }
}

describe('the past days that the paths rest on', () => {
  it('are counted as the answer has them, with the minute they were counted at', () => {
    shown()
    expect(part('The past days')).toHaveTextContent("At 15:00 India VIX stood at 13.72. 151 past days had as much time left and one near it. From them the paths take how the options' volatility moves by itself.")
    expect(within(part('The past days')).queryByRole('table')).not.toBeInTheDocument()
  })

  it.each([
    [14, 'India VIX closed at 13.72 the evening before. It counts until 09:30, because the first minutes of a day move it too much. 151 past days had'],
    [15, 'At 09:30 India VIX stood at 13.72. 151 past days had'],
  ])('are told by the evening’s India VIX while the engine counts by it: %i minutes after the opening', (after, words) => {
    shown(settingWith({ minute_ts: OPENS + after * MINUTE }))
    expect(part('The past days')).toHaveTextContent(words)
  })

  it('do not rest on the minute of the start for how lively today is, but on that of the picture', () => {
    const words = 'How lively today is rests on few minutes so far. Until 09:45 one quiet minute narrows the cloud more than it does later in the day, and one lively minute widens it more.'
    const early = settingWith({ minute_ts: OPENS + 5 * MINUTE })
    const at = (after: number) => pictureWith({ minute_ts: OPENS + after * MINUTE })
    const { unmount } = shown({ ...early, ...at(29) })
    expect(within(part('The past days')).getByText(words)).toBeVisible()
    unmount()
    const later = shown({ ...early, ...at(30) })
    expect(part('The past days')).not.toHaveTextContent('How lively today is')
    later.unmount()
    shown({ ...early, picture: null })
    expect(within(part('The past days')).getByText(words)).toBeVisible()
  })

  it('are counted anew with every answer', () => {
    shown(settingWith({ past_days: { alike: 1310, by_run: [], few: false } }))
    expect(part('The past days')).toHaveTextContent('1,310 past days had')
    expect(part('The past days')).not.toHaveTextContent('Few days')
  })

  it('say as much as fewer days drawn equally often, with the days of the run that has the fewest, which are not those with as much time left', () => {
    const run = (at: number, days: number, different: number | null) => ({ from_ts: THREE + at * MINUTE, to_ts: THREE + (at + 1) * MINUTE, days, different })
    const said = (...runs: ReturnType<typeof run>[]) => {
      cleanup()
      shown(settingWith({ past_days: { alike: 290, by_run: runs, few: false } }))
      return screen.queryByText(/drawn equally often/)?.textContent
    }
    const of = (days: string, different: string) => `The index on the paths is drawn from ${days} past days, some more often than others, so together they say as much as ${different} drawn equally often.`
    expect(said(run(0, 1500, 880))).toBe(of('1,500', '880'))
    expect(said(run(0, 149, 140), run(1, 148, 96), run(2, 120, null))).toBe(of('148', '96'))
    expect(said(run(0, 120, null))).toBeUndefined()
    expect(screen.getByText(/^At 15:00/)).toHaveTextContent('290 past days had as much time left')
  })

  it('are called few with the fewest of them, only when the answer says so', () => {
    const runs = [149, 93, 120].map((days, at) => ({ from_ts: THREE + at * MINUTE, to_ts: THREE + (at + 1) * MINUTE, days, different: days - 9 }))
    shown(settingWith({ past_days: { alike: 151, by_run: runs, few: true } }))
    expect(part('The past days')).toHaveTextContent("how the options' volatility moves by itself.Few days: this rests on 93 past days.The index on the paths")
  })

  it('stand beside the day before, which is said to come from the recorder only while its candles are not there', () => {
    const { unmount } = shown()
    expect(part('The past days')).not.toHaveTextContent('recorder')
    unmount()
    shown(settingWith({ recorded_evening: '2023-03-14' }))
    expect(part('The past days')).toHaveTextContent("The close of 14 March 2023 is from our own recorder, because that day's download has not come yet.")
  })

  it('are told without India VIX where it is not known', () => {
    shown(settingWith({ vix_x100: null }))
    expect(part('The past days')).toHaveTextContent('India VIX is not known at 15:00.')
    expect(part('The past days')).not.toHaveTextContent('stood at')
  })

  it.each([
    [{ '2023': true }, null],
    [{ '2023': false }, 'Nobody has entered the events of 2023, so this day may be one.'],
    [{}, 'Whether the events of 2023 are entered is not known, so this day may be one.'],
  ])('may be special ones where nobody entered the events: %o', (entered, words) => {
    shown(offerWith({ events_entered: entered }))
    expect(part('The past days')).toBeVisible()
    expect(screen.queryByText(/this day may be one/)?.textContent ?? null).toBe(words)
  })
})

describe('what is to be known of the charts', () => {
  const CHARTS = [
    { name: 'NIFTY spot', source: { kind: 'spot' } },
    { name: 'NIFTY ATM straddle', source: { kind: 'atm_straddle' } },
    { name: 'India VIX', source: { kind: 'vix' } },
  ] as const
  const words = (name: string) =>
    within(part(name))
      .getAllByRole('paragraph')
      .map((each) => each.textContent)

  it('stands under the name of each, and a chart like any other is not named', () => {
    shown({ charts: CHARTS, picture: null })
    expect(screen.queryByRole('region', { name: 'NIFTY spot' })).toBeNull()
    expect(words('NIFTY ATM straddle')).toEqual([expect.stringMatching(/^Each path changes to the strike at its own money/)])
    expect(words('India VIX')).toEqual([expect.stringMatching(/^No path is drawn for a volatility/)])
  })

  it('says on an expiry day alone where the closest paths of the at-the-money straddle end', () => {
    const view = shown({ charts: CHARTS, ...settingWith({ days_left: 0 }) })
    expect(words('NIFTY ATM straddle').at(-1)).toMatch(/^After 15:00 on an expiry day this straddle jumps/)
    view.unmount()
    shown({ charts: CHARTS })
    expect(words('NIFTY ATM straddle')).toHaveLength(1)
  })

  it('holds what this picture lacks and what was laid beside the rule, which is then not listed again', () => {
    const [spot, ...others] = PICTURE.charts
    const notes = [
      { about: 'paths', days_left: null, words: 'a made-up sentence' },
      { about: 'near_options', days_left: null, words: 'another' },
    ] as const
    shown({ charts: CHARTS, ...pictureWith({ charts: [{ ...spot, beyond_traded_strikes: true }, ...others] }), ...offerWith({ notes: [...notes] }) })
    expect(spot.of).toBe('spot')
    expect(words('NIFTY spot')).toEqual(['Beyond the last strike that traded at the start.', 'a made-up sentence'])
    expect(words('Notes laid on this server')).toEqual(['Options less than 1.5% from the money: another'])
  })
})

describe('what has been tested', () => {
  it('has a row for a judged test alone, and says nothing of one that is not judged', () => {
    shown()
    expect(rowsOf('What has been tested')).toEqual([['What time takes, 1 day left, 09:30 to 12:00', 'Passed']])
    expect(screen.queryByText(/not tested/i)).not.toBeInTheDocument()
  })

  it('keeps passed and failed apart, test by test', () => {
    const marks = { paths: true, prices: false, after_a_turn: null, after_a_fast_move: true, time_alone: [{ days_left: 0, from: '09:30', to: '12:00', trusted: false }] }
    shown(offerWith({ marks }))
    expect(rowsOf('What has been tested').map(([, verdict]) => verdict)).toEqual(['Passed', 'Not passed', 'Passed', 'Not passed'])
    expect(rowsOf('What has been tested').at(-1)?.[0]).toBe('What time takes, on the expiry day, 09:30 to 12:00')
  })

  it('lists what was laid beside the rule on days like this one, and says where it comes from', () => {
    const view = shown()
    expect(screen.queryByRole('region', { name: 'Notes laid on this server' })).toBeNull()
    view.unmount()
    shown(offerWith({ notes: [{ about: 'paths', days_left: null, words: 'a made-up sentence' }, { about: 'straddle', days_left: [99], words: 'another' }] }))
    expect(part('Notes laid on this server')).toHaveTextContent('The paths: a made-up sentence')
    expect(part('Notes laid on this server')).not.toHaveTextContent('another')
  })

  it('does not call paths untested that have failed', () => {
    shown(offerWith({ marks: { ...OFFER.marks, paths: false } }))
    expect(screen.getByText('These paths have not passed their test.')).toBeVisible()
  })

  it("tells the tool's own record with its days, or why there is none", () => {
    const view = shown()
    expect(part('What has been tested')).not.toHaveTextContent('Its own record')
    view.unmount()
    shown(offerWith({ watch: { since: '2026-09-01', days: 80, closed_outside: 1 } }))
    expect(part('What has been tested')).toHaveTextContent('Since 1 September 2026: 80 days, the real price closed outside the edges on 1.')
  })

  it("counts the days of the straddle's band, and warns above all else when it missed too often", () => {
    const banded = (inside: number, warns: boolean, days_left = 1) => {
      const straddle_band = { last_days: 20, after_each_day: [{ day: '2023-03-14', counted: 20, inside, warns }] }
      return { ...offerWith({ watch: { ...OFFER.watch, straddle_band } }), ...settingWith({ days_left }) }
    }
    const view = shown(banded(18, false))
    expect(part('What has been tested')).toHaveTextContent('The straddle stood inside its band an hour later on 18 of the last 20 days')
    expect(screen.queryByText(/^Careful/)).not.toBeInTheDocument()
    view.unmount()
    const warned = shown(banded(13, true))
    expect(warned.container.firstElementChild?.firstElementChild).toHaveTextContent(/^Careful: on 7 of the last 20 days with 0 or 1 day left/)
    expect(part('What has been tested')).toHaveTextContent('on 13 of the last 20 days')
    warned.unmount()
    shown(banded(13, true, 3))
    expect(screen.queryByText(/^Careful/)).not.toBeInTheDocument()
    expect(part('What has been tested')).toHaveTextContent('on 13 of the last 20 days')
  })

  it("has a place for the straddle's band where nothing else was tested", () => {
    const nothing = { marks: { ...OFFER.marks, time_alone: [] }, spreads: null }
    const view = shown(offerWith(nothing))
    expect(screen.queryByRole('region', { name: 'What has been tested' })).not.toBeInTheDocument()
    view.unmount()
    shown(offerWith({ ...nothing, watch: { ...OFFER.watch, straddle_band: { last_days: 20, after_each_day: [] } } }))
    expect(part('What has been tested')).toHaveTextContent(/^What has been testedThe straddle's band: 0 of 20 days counted so far\.$/)
  })
})

describe('the groups of India VIX', () => {
  it('stand with their bounds and their verdicts, and the one of this start is named', () => {
    const groups = OFFER.vix_groups.map((each, at) => ({ ...each, trusted: [true, false, null][at] }))
    shown(offerWith({ vix_groups: groups }))
    expect(rowsOf('India VIX')).toEqual([
      ['Calm', 'below 12.00', 'Passed'],
      ['Middle, this start', '12.00 to 20.00', 'Not passed'],
    ])
  })

  it('are not there until one is judged, and give their reason where the answer has another', () => {
    const view = shown(offerWith({ vix_groups: [], missing: { vix_groups: 'not_judged_yet' } }))
    expect(screen.queryByRole('heading', { name: 'India VIX' })).not.toBeInTheDocument()
    view.unmount()
    shown(offerWith({ vix_groups: [], missing: { vix_groups: 'unread' } }))
    expect(part('India VIX')).toHaveTextContent('How the paths do on calm and on nervous days is unknown:')
    expect(within(part('India VIX')).queryByRole('table')).not.toBeInTheDocument()
  })

  it.each([
    ['calm', false, 'Not to be trusted yet: on past days that began this calm, the real price left these edges more often than it should.'],
    ['nervous', false, 'Not to be trusted yet: on past days that began this nervous, the real price left these edges more often than it should.'],
    ['middle', false, 'Not to be trusted yet: on past days that began like this one, the real price left these edges more often than it should.'],
    ['calm', true, null],
    ['calm', null, null],
  ] as const)('warn of a start in the %s group with the verdict %s', (group, trusted, words) => {
    shown(settingWith({ vix_group: { group, trusted } }))
    expect(screen.queryByText(/Not to be trusted yet/)?.textContent ?? null).toBe(words)
  })
})

describe('trading halts', () => {
  it.each([
    [{ paths: 0, from_ts: null }, 'None of the 2,000 paths reaches a trading halt.'],
    [{ paths: 1, from_ts: THREE + 5 * MINUTE }, '1 of 2,000 paths reaches a trading halt, at 15:05. Nothing is drawn after it.'],
    [{ paths: 3, from_ts: THREE + 5 * MINUTE }, '3 of 2,000 paths reach a trading halt, the first at 15:05. Nothing is drawn after it.'],
    [{ paths: 3, from_ts: null }, '3 of 2,000 paths reach a trading halt. Nothing is drawn after it.'],
  ])('are counted: %o', (halted, words) => {
    shown(pictureWith({ halted }))
    expect(part('Trading halts')).toHaveTextContent(words)
  })

  it('wait for the first picture', () => {
    shown({ picture: null })
    expect(screen.queryByRole('region', { name: 'Trading halts' })).not.toBeInTheDocument()
    expect(part('The past days')).toBeVisible()
  })
})

describe('the parts a trader cannot act on', () => {
  it("leaves out the rule's numbers, the days of each stretch and what is not built", () => {
    shown({ ...offerWith({ spreads: null, missing: { spreads: 'not_built_yet' } }), ...pictureWith({ missing: { expected: 'not_built_yet' } }) })
    expect(part('Trading halts')).toBeVisible()
    for (const name of ['The rule', 'Not in the picture yet']) {
      expect(screen.queryByRole('region', { name })).not.toBeInTheDocument()
    }
    expect(screen.queryByText(/Past days drawn from|Rule 1/)).not.toBeInTheDocument()
  })

  it.each([
    [{ fast_fall: 1, fast_rise: 4 }, 'Fast-market spreads rest on 1 fast fall and 4 fast rises.'],
    [{ fast_fall: 2, fast_rise: 1 }, 'Fast-market spreads rest on 2 fast falls and 1 fast rise.'],
  ])('tells on how many fast days the spreads rest: %o', (days, words) => {
    shown(offerWith({ spreads: { days } }))
    expect(screen.getByText(words)).toBeVisible()
  })
})

describe('the whole tab', () => {
  it.each([
    ['nothing judged', OFFER],
    ['all passed', PROVEN],
    ['all failed', { ...OFFER, marks: { ...OFFER.marks, paths: false, prices: false, after_a_turn: false, after_a_fast_move: false } }],
  ])('foretells nothing and shows no percentage: %s', (_, offer) => {
    const { container } = shown({ offer })
    expect(container).toHaveTextContent('151 past days')
    expect(container.textContent).not.toMatch(/likel|chance|probab|%/i)
  })

  it('asks the server for nothing', () => {
    const fetched = vi.fn()
    vi.stubGlobal('fetch', fetched)
    shown()
    expect(part('The past days')).toBeVisible()
    expect(fetched).not.toHaveBeenCalled()
  })
})
