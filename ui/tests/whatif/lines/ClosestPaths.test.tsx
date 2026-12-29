import { act, fireEvent, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import type { PictureAnswer, RankedPaths } from '../../../src/api/types/whatif'
import { lifted } from '../../../src/whatif/lifted'
import { PICTURE } from '../answers'
import { MINUTE, THREE, linesTab } from './page'

const one = (rank: number, path: number, average: number, largest: number, now: number) => ({ rank, path, average_gap_paise: average, largest_gap_paise: largest, now_paise: now })

const RANKED: RankedPaths = {
  form: 'average_gap',
  since_ts: THREE,
  scored_ts: THREE + 20 * MINUTE,
  passed: null,
  within_paise: 1420,
  close_paths: 37,
  missing: {},
  closest: [one(1, 1204, 410, 1150, 235), one(2, 31, 465, 980, -310), one(3, 777, 500, 500, 0)],
}
const LISTS = [2_000_000, 1_996_000, 1_999_000].map((paise) => Array.from({ length: 11 }, (_, at) => (at === 10 ? paise + 5000 : paise)))

function ranked(change: Partial<RankedPaths> = {}, lists: readonly (readonly (number | null)[])[] = LISTS): PictureAnswer {
  return { ...PICTURE, ranked: { ...RANKED, ...change }, charts: PICTURE.charts.map((chart) => (chart.of === 'spot' ? { ...chart, ranked: lists } : chart)) }
}

function table() {
  return screen.getByRole('table', { name: 'Closest paths' })
}

function cells() {
  return within(table()).getAllByRole('row').slice(1).map((row) => [...row.children].map((cell) => cell.textContent))
}

const HEADING = 'Closest to the market since 15:00'
const NOTE = 'Close so far says nothing certain about the rest of the day.'
const ONWARD = 'Each line goes on from the present price, by the past days its path is made of.'
const NONE = 'None of the 2,000 paths has stayed close to the market (within 14.2 points on average).'

describe('the table of the closest paths', () => {
  it("holds the answer's ranks, order and gaps in points, and where each closes", () => {
    linesTab({ picture: ranked(), position: THREE + 20 * MINUTE })
    expect(screen.getByRole('heading', { name: HEADING })).toBeVisible()
    expect(screen.getByText('37 of 2,000 paths stayed within 14.2 points of NIFTY on average.')).toBeVisible()
    expect(within(table()).getAllByRole('columnheader').map((each) => each.textContent)).toEqual(['Rank', 'Line', 'Average gap', 'Largest gap', 'Now', 'At the close'])
    expect(cells()).toEqual([
      ['1', '', '4.1', '11.5', '+2.4', '20,050'],
      ['2', '', '4.7', '9.8', '−3.1', '20,010'],
      ['3', '', '5.0', '5.0', '0.0', '20,040'],
    ])
    expect(screen.getByText(ONWARD)).toBeVisible()
    expect(screen.getByText(NOTE)).toBeVisible()
    expect(screen.getByText(HEADING, { selector: 'fieldset *' })).toBeVisible()
    expect(screen.queryByText(/score/i)).toBeNull()
  })

  it('says that no path has stayed close, and shows no table then', () => {
    linesTab({ picture: ranked({ closest: [], close_paths: 0 }, []) })
    expect(screen.getByText(NONE)).toBeVisible()
    expect(screen.queryByText(ONWARD)).toBeNull()
    expect(screen.queryByRole('table', { name: 'Closest paths' })).toBeNull()
  })

  it.each([
    ['too_early', 'Too early to say. The paths are ranked from 15:15.'],
    ['no_index', 'Not ranked: the index has no price since then.'],
    ['not_built_yet', 'Not ranked: not built yet.'],
  ])('says why nothing is ranked where the reason is %s', (reason, words) => {
    linesTab({ picture: ranked({ closest: [], within_paise: null, close_paths: null, missing: { closest: reason as 'too_early' } }, []) })
    expect(screen.getByText(words)).toBeVisible()
    expect(screen.queryByRole('table', { name: 'Closest paths' })).toBeNull()
  })

  it('reads unknown where a figure is unknown, never 0', () => {
    const closest = [{ rank: 1, path: 1204, average_gap_paise: null, largest_gap_paise: null, now_paise: null }]
    linesTab({ picture: ranked({ closest }, LISTS.map((list) => list.map(() => null))) })
    expect(cells()[0]).toEqual(['1', '', 'unknown', 'unknown', 'unknown', 'unknown'])
  })

  it('lifts the path of the row that is pointed at or focused, and marks the row of a line that is pointed at in a chart', () => {
    linesTab({ picture: ranked() })
    const [, first, second] = within(table()).getAllByRole('row')
    fireEvent.pointerEnter(first)
    expect(lifted.now()).toBe(1204)
    fireEvent.pointerLeave(first)
    expect(lifted.now()).toBeNull()
    act(() => second.focus())
    expect(lifted.now()).toBe(31)
    act(() => second.blur())
    act(() => lifted.put(31))
    expect(second).toHaveAttribute('data-lifted', 'true')
    expect(first).not.toHaveAttribute('data-lifted')
    act(() => lifted.put(null))
  })

  it('is left out while the answer holds no ranking, and has its own switch', async () => {
    const { onSwitches } = linesTab()
    expect(screen.queryByRole('heading', { name: /^Closest to the market/ })).toBeNull()
    await userEvent.click(screen.getByRole('checkbox', { name: 'The ten closest paths' }))
    expect(onSwitches).toHaveBeenLastCalledWith(expect.objectContaining({ closest: false, cloud: true }))
  })
})
