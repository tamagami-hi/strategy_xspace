import { render, screen, within } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import type { WhatIfTurns } from '../../src/api/types/whatif'
import { TurnsPart } from '../../src/whatif/TurnsPart'
import type { WhatIfPartProps } from '../../src/whatif/part'
import { OFFER, SETTING } from './answers'
import { CLOSE, ON_EXPIRY, PROVEN, partProps } from './timeAnswers'
import { MANY, pictureOf } from './turnAnswers'

const NOT_FORETOLD = 'Which of them comes is not foretold: these paths are picked by what they do later.'
const NOT_TESTED = 'Not tested yet: these paths have not been held against past days.'
const FALLS = 'Fall hard and come back'
const RISES = 'Rise hard and fall back'

function shown(turns: WhatIfTurns | null, changed: Partial<WhatIfPartProps> = {}) {
  render(<TurnsPart {...partProps({ offer: PROVEN, picture: pictureOf(turns), shown: ['spot', 'atm_straddle'], ...changed })} />)
}

function way(name: string) {
  return screen.getByRole('region', { name })
}

function rowsOf(name: string) {
  const groups = within(way(name)).getAllByRole('rowheader')
  return groups.map((head) => [head.textContent, ...within(head.closest('tbody') as HTMLElement).getAllByRole('cell').map((each) => each.textContent)])
}

describe('days that turn', () => {
  it("counts the paths and, beside each, the past days, all of it the answer's", () => {
    shown(MANY)
    expect(way(FALLS)).toHaveTextContent('214 of 2,000 paths fall hard and come back')
    expect(way(FALLS)).toHaveTextContent('11 of 151 past days did so from this hour')
    expect(way(RISES)).toHaveTextContent('187 of 2,000 paths rise hard and fall back')
    expect(way(RISES)).toHaveTextContent('8 of 151 past days did so from this hour')
    expect(screen.getByText('396 of 2,000 paths and 17 of 151 past days did one of the two.')).toBeVisible()
  })

  it('counts anew with every answer', () => {
    const { on_the_paths: paths, on_past_days: past } = MANY
    shown({
      ...MANY,
      on_the_paths: { ...paths, down_and_up: { ...paths.down_and_up, count: 1204 } },
      on_past_days: { ...past, down_and_up: { count: 1, of: 93 } },
    })
    expect(way(FALLS)).toHaveTextContent('1,204 of 2,000 paths')
    expect(way(FALLS)).toHaveTextContent('1 of 93 past days did so')
  })

  it.each([
    [0.9, 0.7, 'Until 15:15 the paths move 0.90 of a usual day by India VIX and the past days 0.70 of theirs: livelier paths turn more often, so the two counts do not contradict each other.'],
    [0.7, 0.9, 'Until 15:15 the paths move 0.70 of a usual day by India VIX and the past days 0.90 of theirs.'],
    [0.801, 0.8, 'Until 15:15 the paths move 0.80 of a usual day by India VIX and the past days 0.80 of theirs.'],
  ])('says how lively the paths are drawn beside the past days: %d and %d', (paths, past, words) => {
    shown({ ...MANY, moves_beside_a_usual_day: { on_the_paths: paths, on_past_days: past } })
    expect(screen.getByText(/of a usual day by India VIX/)).toHaveTextContent(new RegExp(`^${words.replaceAll('.', '\\.')}$`))
  })

  it('explains a smaller count by calmer paths, and nothing that liveliness does not explain', () => {
    const seldom = { ...MANY, on_the_paths: { ...MANY.on_the_paths, either_way: 20 } }
    const view = render(<TurnsPart {...partProps({ offer: PROVEN, picture: pictureOf({ ...seldom, moves_beside_a_usual_day: { on_the_paths: 0.7, on_past_days: 0.9 } }) })} />)
    expect(view.container).toHaveTextContent('0.90 of theirs: calmer paths turn less often, so the two counts do not contradict each other.')
    view.unmount()
    shown(seldom)
    expect(screen.getByText(/of a usual day by India VIX/)).toHaveTextContent(/0\.70 of theirs\.$/)
  })

  it.each([
    [undefined, {}, 'the answer gives no reason'],
    [{ on_the_paths: 0.9, on_past_days: null }, { moves_beside_a_usual_day: 'no_volatility' }, 'India VIX is not known'],
  ] as const)('says that it is unknown where the answer does not have it: %o', (moves, missing, reason) => {
    shown({ ...MANY, moves_beside_a_usual_day: moves, missing })
    expect(screen.getByText(`How lively the paths are drawn beside the past days is unknown: ${reason}.`)).toBeVisible()
    expect(screen.queryByText(/of a usual day by India VIX/)).not.toBeInTheDocument()
  })

  it('says what counts as hard and as coming back, and until when', () => {
    shown(MANY)
    expect(screen.getByText('Hard is a move of 0.65% or more after the start, on a past day by its own India VIX; coming back takes back at least three quarters of it by 15:15.')).toBeVisible()
  })

  it('has the call and the put at the money with no chart of an option open', () => {
    shown(MANY)
    expect(rowsOf(FALLS)).toEqual([
      ['NIFTY 20,000 CE', '₹69.15', '₹31.00 ₹16.00 to ₹56.00', '₹63.00 ₹48.00 to ₹88.00'],
      ['NIFTY 20,000 PE', '₹64.60', '₹123.00 ₹108.00 to ₹148.00', '₹52.00 ₹37.00 to ₹77.00'],
    ])
    expect(rowsOf(RISES)[0]).toEqual(['NIFTY 20,000 CE', '₹69.15', '₹128.50 ₹113.50 to ₹153.50', '₹56.00 ₹41.00 to ₹81.00'])
  })

  it('adds each option with a chart, once, and calls one without an answer unknown', () => {
    shown(MANY, { shown: ['spot', 'pe:2000000', 'pe:1990000', 'ce:2010000', 'iv:pe:2000000'] })
    const rows = rowsOf(FALLS)
    expect(rows.map(([name]) => name)).toEqual(['NIFTY 20,000 CE', 'NIFTY 20,000 PE', 'NIFTY 19,900 PE', 'NIFTY 20,100 CE'])
    expect(rows[3]).toEqual(['NIFTY 20,100 CE', 'unknown', 'unknown', 'unknown'])
  })

  it('puts the three moments and the minute of the turn together', () => {
    shown(MANY)
    const heads = (name: string) => within(way(name)).getAllByRole('columnheader').map((each) => each.textContent)
    expect(heads(FALLS)).toEqual(['Now', 'At the low', 'At 15:15'])
    expect(heads(RISES)).toEqual(['Now', 'At the high', 'At 15:15'])
    expect(way(FALLS)).toHaveTextContent('The low comes at 15:06 on the middle one of them, on 90 of 100 between 15:02 and 15:11.')
    expect(way(RISES)).toHaveTextContent('The high comes at 15:07 on the middle one of them, on 90 of 100 between 15:03 and 15:12.')
    expect(way(FALLS)).toHaveTextContent('Of these paths alone: the middle one, and where 90 of 100 lie.')
  })

  it('calls the end of an expiry day the settlement', () => {
    shown({ ...MANY, until_ts: CLOSE }, { setting: ON_EXPIRY })
    expect(within(way(FALLS)).getAllByRole('columnheader').at(-1)).toHaveTextContent('At the settlement')
    expect(screen.getByText(/three quarters of it by the settlement\.$/)).toBeVisible()
  })

  it('shows the count alone for fewer than 100 such paths, whatever else the answer holds', () => {
    const { on_the_paths: paths } = MANY
    shown({ ...MANY, on_the_paths: { ...paths, down_and_up: { ...paths.down_and_up, count: 99 } } })
    expect(way(FALLS)).toHaveTextContent('99 of 2,000 paths')
    expect(way(FALLS)).toHaveTextContent('Fewer than 100 such paths, so the count stands alone.')
    expect(way(FALLS)).not.toHaveTextContent(/₹|The low comes/)
    expect(way(RISES)).toHaveTextContent('₹')
  })

  it('takes exactly 100 such paths for enough', () => {
    const { on_the_paths: paths } = MANY
    shown({ ...MANY, on_the_paths: { ...paths, down_and_up: { ...paths.down_and_up, count: 100 } } })
    expect(way(FALLS)).toHaveTextContent('The low comes at 15:06')
    expect(way(FALLS)).not.toHaveTextContent('Fewer than 100')
  })

  it.each([
    [false, 'What a put and a call are worth after the turn is not shown: on past days volatility cooled in more ways than on the paths.'],
    [null, 'What a put and a call are worth after the turn is not shown yet: how volatility cools after one has not been held against past days.'],
  ])('shows no premium before its mark has passed (%s), and its reason in place', (passed, words) => {
    const offer = { ...PROVEN, marks: { ...PROVEN.marks, after_a_turn: passed } }
    for (const premiums of [null, MANY.premiums]) {
      const view = render(<TurnsPart {...partProps({ offer, picture: pictureOf({ ...MANY, premiums, missing: { premiums: 'after_a_turn_not_passed' } }) })} />)
      expect(view.container).toHaveTextContent(words)
      expect(view.container).not.toHaveTextContent('₹')
      expect(view.container).toHaveTextContent('The low comes at 15:06')
      view.unmount()
    }
  })

  it('says that a premium is missing where the mark has passed and none came', () => {
    shown({ ...MANY, premiums: null, missing: { premiums: 'no_smile' } })
    expect(screen.getByText('What a put and a call are worth after the turn is not known: no option around the index traded at this minute.')).toBeVisible()
  })

  it.each([
    ['many turn', MANY, SETTING],
    ['few turn', { ...MANY, on_the_paths: { ...MANY.on_the_paths, down_and_up: { count: 3, of: 2000, turn_ts: null }, up_and_down: { count: 0, of: 2000, turn_ts: null }, either_way: 3 } }, SETTING],
    ['nothing was counted', null, SETTING],
  ])('says always that nothing is foretold: %s', (_, turns, setting) => {
    shown(turns, { setting })
    expect(screen.getByText(NOT_FORETOLD)).toBeVisible()
  })

  it('says it before the first picture too, and what the tab waits for', () => {
    render(<TurnsPart {...partProps({ picture: null })} />)
    expect(screen.getByText('Paths that turn are counted with the first picture.')).toBeVisible()
    expect(screen.getByText(NOT_FORETOLD)).toBeVisible()
  })

  it.each([
    [{ turns: 'too_late' }, 'too little of the day is left'],
    [{ turns: 'no_volatility' }, 'India VIX is not known'],
    [{}, 'the answer gives no reason'],
  ] as const)('says of a picture without a count that none is there and names the one reason: %o', (missing, reason) => {
    render(<TurnsPart {...partProps({ picture: pictureOf(null, missing) })} />)
    expect(screen.getByText(`No turn is counted from this minute: ${reason}.`)).toBeVisible()
    expect(screen.queryByText(/of 2,000/)).not.toBeInTheDocument()
  })

  it('says beside the counts that the paths are not tested, until they are', () => {
    shown(MANY, { offer: OFFER })
    expect(screen.getByText(NOT_TESTED)).toBeVisible()
  })

  it('does not call paths untested that have failed their test', () => {
    shown(MANY, { offer: { ...PROVEN, marks: { ...PROVEN.marks, paths: false } } })
    expect(screen.getByText('These paths have not passed their test.')).toBeVisible()
    expect(screen.queryByText(NOT_TESTED)).not.toBeInTheDocument()
  })

  it('takes those words away once the paths have passed', () => {
    shown(MANY)
    expect(way(FALLS)).toBeVisible()
    expect(screen.queryByText(/not tested yet|not passed their test/i)).not.toBeInTheDocument()
  })

  it('writes one path as one', () => {
    const { on_the_paths: paths } = MANY
    shown({ ...MANY, on_the_paths: { ...paths, down_and_up: { count: 1, of: 2000, turn_ts: null }, up_and_down: { count: 1, of: 2000, turn_ts: null } } })
    expect(way(FALLS)).toHaveTextContent('1 of 2,000 paths falls hard and comes back')
    expect(way(RISES)).toHaveTextContent('1 of 2,000 paths rises hard and falls back')
  })

  it('asks the server for nothing of its own', () => {
    const fetched = vi.fn()
    vi.stubGlobal('fetch', fetched)
    shown(MANY)
    expect(way(FALLS)).toBeVisible()
    expect(fetched).not.toHaveBeenCalled()
  })
})
