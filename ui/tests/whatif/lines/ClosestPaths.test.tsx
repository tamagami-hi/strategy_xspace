import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import type { PictureAnswer, RankedPaths } from '../../../src/api/types/whatif'
import { lifted } from '../../../src/whatif/lifted'
import { PICTURE } from '../answers'
import { MINUTE, THREE, linesTab } from './page'

const RANKED: RankedPaths = {
  form: 'place',
  since_ts: THREE,
  scored_ts: THREE + 20 * MINUTE,
  passed: null,
  one_is_near: true,
  missing: {},
  closest: [
    { rank: 1, path: 1204, score: 87 },
    { rank: 2, path: 31, score: 60 },
    { rank: 3, path: 777, score: 58 },
  ],
}
const LISTS = [2_000_000, 1_996_000, 1_999_000].map((paise) => Array.from({ length: 31 }, (_, at) => (at === 30 ? paise + 5000 : at === 20 ? paise : paise - 900)))

function ranked(change: Partial<RankedPaths> = {}, lists: readonly (readonly (number | null)[])[] = LISTS): PictureAnswer {
  return { ...PICTURE, ranked: { ...RANKED, ...change }, charts: PICTURE.charts.map((chart) => (chart.of === 'spot' ? { ...chart, ranked: lists } : chart)) }
}

function table() {
  return screen.getByRole('table', { name: 'Closest so far' })
}

function cells() {
  return within(table()).getAllByRole('row').slice(1).map((row) => [...row.children].map((cell) => cell.textContent))
}

const NEVER = /%|likel|chance|probab/i

describe('the table of the ten closest paths', () => {
  it("holds the answer's ranks, scores and order, how far each stands from the market at the scored minute, and where it closes", async () => {
    linesTab({ picture: ranked(), position: THREE + 20 * MINUTE })
    expect(screen.getByRole('heading', { name: 'Closest so far, since 15:00' })).toBeVisible()
    await waitFor(() => expect(cells()[0][3]).not.toBe('unknown'))
    expect(cells()).toEqual([
      ['1', '', '87', '+36', '20,050'],
      ['2', '', '60', '−4', '20,010'],
      ['3', '', '58', '+26', '20,040'],
    ])
    expect(screen.queryByText('Today runs like none of the drawn paths.')).toBeNull()
    expect(screen.getByText('Closest so far, since 15:00', { selector: 'fieldset *' })).toBeVisible()
  })

  it('says until when it is too early, and shows no table then', () => {
    linesTab({ picture: ranked({ closest: [], scored_ts: THREE + 9 * MINUTE, one_is_near: null, missing: { closest: 'too_early' } }, []) })
    expect(screen.getByText('Too early to say. The first scores come at 15:15.')).toBeVisible()
    expect(screen.queryByRole('table', { name: 'Closest so far' })).toBeNull()
    expect(screen.queryByText('Today runs like none of the drawn paths.')).toBeNull()
  })

  it('says that the index is missing where the answer gives that reason, and takes no other for it', () => {
    linesTab({ picture: ranked({ closest: [], one_is_near: null, missing: { closest: 'no_index' } }, []) })
    expect(screen.getByText('No score: the index has no price since then.')).toBeVisible()
  })

  it('names any other reason as it stands', () => {
    linesTab({ picture: ranked({ closest: [], one_is_near: null, missing: { closest: 'not_built_yet' } }, []) })
    expect(screen.getByText('No score: not built yet.')).toBeVisible()
  })

  it('says that the day runs like none of the paths only when the answer says so, the ten staying', () => {
    linesTab({ picture: ranked({ one_is_near: false, missing: {} }) })
    expect(screen.getByText('Today runs like none of the drawn paths.')).toBeVisible()
    expect(cells()).toHaveLength(3)
  })

  it.each([null, false, true])('never calls a score a chance or gives it a percent sign, its test being %s', (passed) => {
    linesTab({ picture: ranked({ passed }) })
    const part = screen.getByRole('heading', { name: /^Closest so far/ }).closest('section')
    expect(part?.textContent).toContain('It is no percentage, and a path that has fitted so far need not fit for the rest of the day.')
    expect(part?.textContent).not.toMatch(NEVER)
  })

  it('reads unknown where a price is unknown, never 0', () => {
    linesTab({ picture: ranked({}, LISTS.map((list) => list.map(() => null))) })
    expect(cells()[0]).toEqual(['1', '', '87', 'unknown', 'unknown'])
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
    expect(screen.queryByRole('heading', { name: /^Closest so far/ })).toBeNull()
    await userEvent.click(screen.getByRole('checkbox', { name: 'The ten closest paths' }))
    expect(onSwitches).toHaveBeenLastCalledWith(expect.objectContaining({ closest: false, cloud: true }))
  })
})
