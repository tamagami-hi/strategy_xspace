import { render, screen, within } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import type { PictureAnswer, WhatIfOffer, WhatIfSetting } from '../../../src/api/types/whatif'
import { BasisPart } from '../../../src/whatif/basis/BasisPart'
import type { WhatIfPartProps } from '../../../src/whatif/part'
import { OFFER, PICTURE, SETTING } from '../answers'
import { MINUTE, PROVEN, THREE, partProps } from '../timeAnswers'

const NOT_TESTED = 'Not tested yet: these paths have not been held against past days.'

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
    expect(part('The past days')).toHaveTextContent('At 15:00 India VIX stood at 13.72. 151 past days had as much time left and one near it.')
    expect(rowsOf('The past days')).toEqual([['15:00 to 15:30', '149']])
  })

  it('are counted anew with every answer, one row for each stretch of the paths', () => {
    const runs = [
      { from_ts: THREE, to_ts: THREE + 15 * MINUTE, days: 1204 },
      { from_ts: THREE + 15 * MINUTE, to_ts: THREE + 30 * MINUTE, days: 93 },
    ]
    shown(settingWith({ past_days: { alike: 1310, by_run: runs, few: false } }))
    expect(part('The past days')).toHaveTextContent('1,310 past days had')
    expect(rowsOf('The past days')).toEqual([
      ['15:00 to 15:15', '1,204'],
      ['15:15 to 15:30', '93'],
    ])
    expect(part('The past days')).not.toHaveTextContent('Few days')
  })

  it('are called few with the fewest of them, only when the answer says so', () => {
    const runs = [149, 93, 120].map((days, at) => ({ from_ts: THREE + at * MINUTE, to_ts: THREE + (at + 1) * MINUTE, days }))
    shown(settingWith({ past_days: { alike: 151, by_run: runs, few: true } }))
    expect(part('The past days')).toHaveTextContent('Few days: this rests on 93 past days.')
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

describe('the rule', () => {
  it('is named with what it was made on, how it works and the years it has numbers for', () => {
    shown()
    const rule = part('The rule')
    expect(rule).toHaveTextContent("Rule 1, made on NIFTY: a sentence of the rule's own on how it moves volatility.")
    expect(rule).toHaveTextContent('It has numbers of its own for 2020, 2021, 2022, 2023, 2025 and 2026, each made from earlier days alone.')
    expect(rule).toHaveTextContent('How the smile usually bends as time passes is in it.')
  })

  it('says when the usual bend of the smile is not in it', () => {
    shown(offerWith({ rule: { ...(OFFER.rule as NonNullable<WhatIfOffer['rule']>), years: [2021], bends: false } }))
    expect(part('The rule')).toHaveTextContent('It has numbers of its own for 2021, made from earlier days alone.')
    expect(part('The rule')).toHaveTextContent('How the smile usually bends as time passes is not in it.')
  })

  it('shows its numbers for this start with their ranges and the days they rest on', () => {
    shown()
    expect(part('The rule')).toHaveTextContent('Its numbers for this start rest on 700 past days.')
    expect(rowsOf('The rule')).toEqual([
      ['How volatility answers a fall', '0.50', '0.40 to 0.60'],
      ['How volatility answers a rise', '0.50', '0.40 to 0.60'],
      ['What passing time does to it', '0.50', '0.40 to 0.60'],
      ['Its own drift', '0.50', '0.40 to 0.60'],
    ])
  })

  it('calls a range and a count unknown that the answer does not have, never 0', () => {
    const numbers = [{ name: 'follows_a_fall', value: 1.25, from: null, to: null }]
    shown(settingWith({ rests_on: { days: null, numbers } }))
    expect(part('The rule')).toHaveTextContent('On how many past days its numbers for this start rest is unknown.')
    expect(rowsOf('The rule')).toEqual([['How volatility answers a fall', '1.25', 'unknown']])
  })

  it('says that no numbers came where none did', () => {
    shown(settingWith({ rests_on: { days: null, numbers: [] } }))
    expect(part('The rule')).toHaveTextContent('Its numbers for this start are unknown: the answer gives no reason.')
    expect(within(part('The rule')).queryByRole('table')).not.toBeInTheDocument()
  })

  it('is not there where none is installed', () => {
    shown(offerWith({ rule: null }))
    expect(part('The rule')).toHaveTextContent('No rule is installed, so nothing can be drawn.')
  })
})

describe('what has been tested', () => {
  it('says of every test that it has not been judged, until it has', () => {
    shown()
    expect(screen.getByText(NOT_TESTED)).toBeVisible()
    expect(rowsOf('What has been tested')).toEqual([
      ['The paths, against past days', 'Not tested yet'],
      ["The rule's prices, against real ones", 'Not tested yet'],
      ['What options are worth after a turn', 'Not tested yet'],
      ['What brings a peak back after a fast move', 'Not tested yet'],
      ['What time takes, 1 day left, 09:30 to 12:00', 'Passed'],
      ['What time takes, 1 day left, 12:00 to 15:30', 'Not tested yet'],
    ])
  })

  it('keeps passed, failed and not tested apart, test by test', () => {
    const marks = { paths: true, prices: false, after_a_turn: null, after_a_fast_move: true, time_alone: [{ days_left: 0, from: '09:30', to: '12:00', trusted: false }] }
    shown(offerWith({ marks }))
    expect(rowsOf('What has been tested').map(([, verdict]) => verdict)).toEqual(['Passed', 'Not passed', 'Not tested yet', 'Passed', 'Not passed'])
    expect(rowsOf('What has been tested').at(-1)?.[0]).toBe('What time takes, on the expiry day, 09:30 to 12:00')
    expect(screen.queryByText(NOT_TESTED)).not.toBeInTheDocument()
  })

  it('has a row for time without any part of it judged', () => {
    shown(offerWith({ marks: { ...OFFER.marks, time_alone: [] } }))
    expect(rowsOf('What has been tested').at(-1)).toEqual(['What time takes', 'Not tested yet'])
  })

  it('does not call paths untested that have failed', () => {
    shown(offerWith({ marks: { ...OFFER.marks, paths: false } }))
    expect(screen.getByText('These paths have not passed their test.')).toBeVisible()
  })

  it("tells the tool's own record with its days, or why there is none", () => {
    const view = shown()
    expect(part('What has been tested')).toHaveTextContent('Its own record since 1 September 2026 is not known: those days are kept unseen until the tool has been tested on them.')
    view.unmount()
    shown(offerWith({ watch: { since: '2026-09-01', days: 80, closed_outside: 1 } }))
    expect(part('What has been tested')).toHaveTextContent('Since 1 September 2026: 80 days, the real price closed outside the edges on 1.')
  })
})

describe('the groups of India VIX', () => {
  it('stand with their bounds and their verdicts, and the one of this start is named', () => {
    const groups = OFFER.vix_groups.map((each, at) => ({ ...each, trusted: [true, false, null][at] }))
    shown(offerWith({ vix_groups: groups }))
    expect(rowsOf('India VIX')).toEqual([
      ['Calm', 'below 12.00', 'Passed'],
      ['Middle, this start', '12.00 to 20.00', 'Not passed'],
      ['Nervous', '20.00 and above', 'Not tested yet'],
    ])
  })

  it('give their reason where there are none', () => {
    shown(offerWith({ vix_groups: [], missing: { vix_groups: 'not_judged_yet' } }))
    expect(part('India VIX')).toHaveTextContent('How the paths do on calm and on nervous days is unknown: it has not been held against past days yet.')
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

describe('what is not in the picture yet', () => {
  it('is what the answers call not built, each once and in plain words', () => {
    const [spot, straddle] = PICTURE.charts
    const charts = [spot, { ...straddle, missing: { some_part: 'not_built_yet', middle: 'halted' } as const }]
    shown({
      ...offerWith({ spreads: null, missing: { spreads: 'not_built_yet', vix_groups: 'not_judged_yet' } }),
      ...pictureWith({ charts, missing: { expected: 'not_built_yet', spreads: 'not_built_yet', turns: 'too_late' } }),
    })
    const listed = within(part('Not in the picture yet')).getAllByRole('listitem').map((each) => each.textContent)
    expect(listed).toEqual(['The wider spreads of a fast market', 'What the options price to the close', 'Some part'])
  })

  it('has no place where nothing is missing', () => {
    shown()
    expect(part('Trading halts')).toBeVisible()
    expect(screen.queryByRole('region', { name: 'Not in the picture yet' })).not.toBeInTheDocument()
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
    expect(part('The rule')).toBeVisible()
    expect(fetched).not.toHaveBeenCalled()
  })
})
