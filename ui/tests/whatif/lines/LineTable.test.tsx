import { act, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { describe, expect, it } from 'vitest'
import type { PictureAnswer } from '../../../src/api/types/whatif'
import { readChartTheme } from '../../../src/charts/chartTheme'
import { lineLook } from '../../../src/whatif/charts/paint'
import { FIRST_SWITCHES } from '../../../src/whatif/switches'
import { PICTURE } from '../answers'
import { json } from '../../pages/admin/serve'
import { MINUTE, NO_LINE, REAL_STRADDLE, SPOT, STRADDLE, THREE, columns, linesTab, reply, row } from './page'

const TWENTY_PAST = THREE + 20 * MINUTE
const WHOLE = { ...FIRST_SWITCHES, realDay: true }

function withTables(change: (tables: NonNullable<PictureAnswer['charts'][number]['tables']>) => unknown): PictureAnswer {
  return {
    ...PICTURE,
    charts: PICTURE.charts.map((chart) => (chart.tables ? { ...chart, tables: change(chart.tables) } : chart)),
  } as PictureAnswer
}

describe('the table of the lines, on its side', () => {
  it('has a column for each line and a row for each figure', () => {
    linesTab()
    expect(columns()).toEqual(['Lower', 'Normal', 'Upper', 'Added'])
    expect(row('Close')).toEqual(['19,915', '20,013', '20,095', '20,032'])
    expect(row('Change')).toEqual(['−0.45%−90', '+0.04%+9', '+0.45%+90', '+0.13%+27'])
    expect(row('Lowest')).toEqual(['19,91515:30', '20,00515:00', '20,00515:00', '20,00515:00'])
    expect(row('Highest')).toEqual(['20,00515:00', '20,01315:30', '20,09515:30', '20,05015:20'])
    expect(row('Largest hour')).toEqual(['−90', '+9', '+90', '+45'])
    expect(screen.getByText('Straddle at 20,000, at the money at the start, ₹')).toBeInTheDocument()
    expect(row('Highest', 1)).toEqual(['146.0015:30', '133.7515:00', '150.6015:30', '136.6015:20'])
    expect(row('Lowest', 1)).toEqual(['133.7515:00', '129.1015:30', '133.7515:00', '131.2015:30'])
    expect(row('Close', 1)).toEqual(['146.00', '129.10', '150.60', '131.20'])
  })

  it("names the strike of the pair the picture itself holds, and reads the real day at the same one", async () => {
    const held = 'GET /api/v1/replays/r1/series?of=straddle&strike_paise=2005000'
    const picture = { ...PICTURE, charts: PICTURE.charts.map((chart) => (chart.of === 'spot' ? { ...chart, held_strike_paise: 2_005_000 } : chart)) }
    const { sent } = linesTab({ picture, position: TWENTY_PAST }, { [held]: json(reply(REAL_STRADDLE)) })
    expect(screen.getByText('Straddle at 20,050, at the money at the start, ₹')).toBeInTheDocument()
    await waitFor(() => expect(sent.map(({ method, path }) => `${method} ${path}`)).toContain(held))
  })

  it('shows over each column the line as the charts draw it', async () => {
    linesTab({ position: TWENTY_PAST })
    await waitFor(() => expect(columns()).toContain('Real'))
    const theme = readChartTheme()
    const dashes = screen.getAllByRole('columnheader').slice(0, 5).map((each) => each.querySelector('line')?.getAttribute('stroke-dasharray'))
    const looks = (['lower', 'normal', 'upper', 'added', 'real'] as const).map((name) => lineLook(name, theme))
    expect(dashes).toEqual(looks.map(({ dash }) => dash.join(' ')))
    expect(dashes.slice(0, 3)).toEqual(['', '', ''])
  })

  it('has no column for an added line that is not there', () => {
    linesTab({ setting: NO_LINE, picture: withTables((tables) => tables.filter(({ line }) => line !== 'added')) })
    expect(columns()).toEqual(['Lower', 'Normal', 'Upper'])
  })

  it('reads unknown where a figure is unknown, and never 0', () => {
    const nowhere = { paise: null, ts: null }
    linesTab({
      picture: withTables((tables) =>
        tables.slice(0, 1).map((each) => ({ ...each, close_paise: null, change_percent: null, lowest: nowhere, straddle: null })),
      ),
    })
    expect([row('Close'), row('Change'), row('Lowest'), row('Close', 1)]).toEqual([['unknown'], ['unknown'], ['unknown'], ['unknown']])
  })

  it('says that the figures come with the picture where there is none yet', () => {
    linesTab({ picture: null })
    expect(screen.queryByRole('table')).toBeNull()
    expect(screen.getByText('The figures of the lines come with the picture.')).toBeInTheDocument()
  })

  it('takes its width from the column it stands in and shares it evenly', () => {
    const css = readFileSync(join(process.cwd(), 'src', 'styles', 'whatIfLines.module.css'), 'utf8')
    const table = /\.table \{([^}]*)\}/.exec(css)?.[1] ?? ''
    expect(table).toMatch(/table-layout: fixed;/)
    expect(table).toMatch(/width: 100%;/)
  })
})

describe('the real day beside the lines', () => {
  it('shows nothing after the minute of the replay while the switch is off', async () => {
    const { put, sent, view } = linesTab()
    await waitFor(() => expect(sent.map(({ method, path }) => `${method} ${path}`)).toEqual([SPOT, STRADDLE]))
    expect(columns()).not.toContain('Real')
    expect(screen.getByText('The real day joins the table once the day has gone on.')).toBeInTheDocument()
    act(() => put({ position: TWENTY_PAST + 30_000 }))
    await waitFor(() => expect(row('Close').at(-1)).toBe('19,96415:20'))
    expect(columns()).toEqual(['Lower', 'Normal', 'Upper', 'Added', 'Real'])
    expect(row('Change').at(-1)).toBe('−0.20%−40')
    expect(row('Highest').at(-1)).toBe('20,00415:00')
    expect(row('Highest', 1).at(-1)).toBe('136.0015:20')
    expect(row('Close', 1).at(-1)).toBe('136.0015:20')
    expect(screen.getByText('Real: the day itself from the start, 15:00, to 15:20, as far as it has gone.')).toBeInTheDocument()
    expect(view.container.textContent).not.toMatch(/20,304|184\.00/)
  })

  it('goes on to the close once the switch is on, from the minute of the picture as the lines do', async () => {
    const picture = { ...PICTURE, minute_ts: THREE + 10 * MINUTE }
    const { put } = linesTab({ picture, position: TWENTY_PAST, switches: WHOLE })
    await waitFor(() => expect(row('Close').at(-1)).toBe('20,304'))
    expect(row('Highest').at(-1)).toBe('20,30415:21')
    expect(row('Lowest').at(-1)).toBe('19,96415:20')
    expect(row('Largest hour').at(-1)).toBe('+340')
    expect(row('Change').at(-1)).toBe('+1.60%+320')
    expect(row('Close', 1).at(-1)).toBe('184.00')
    expect(screen.getByText('Real: the day itself from 15:10 to the close, over the same minutes as the lines.')).toBeInTheDocument()
    act(() => put({ switches: FIRST_SWITCHES }))
    expect(row('Close').at(-1)).toBe('19,96415:20')
  })

  it('says what could not be read, and leaves its column out', async () => {
    const failed = json({ error: { code: 'internal', message: 'the made-up read failed' } }, 500)
    linesTab({ position: TWENTY_PAST }, { [SPOT]: failed })
    await screen.findByText(/the made-up read failed/)
    expect(columns()).not.toContain('Real')
  })
})

describe('the switches of all charts', () => {
  it('turns one at a time and leaves the others, and asks the what-if for nothing', async () => {
    const { onAsk, onSwitches, sent } = linesTab({ position: TWENTY_PAST })
    await waitFor(() => expect(row('Close').at(-1)).toBe('19,96415:20'))
    const names = [
      ['The cloud', 'cloud'],
      ["The day's first cloud, as an outline", 'outline'],
      ['The edges as drawn 60 minutes before', 'trace'],
      ['The levels of the day before', 'pivots'],
      ['The whole real day', 'realDay'],
    ] as const
    let held = FIRST_SWITCHES
    for (const [name, key] of names) {
      const box = screen.getByRole('checkbox', { name })
      expect((box as HTMLInputElement).checked).toBe(held[key])
      await userEvent.click(box)
      held = { ...held, [key]: !held[key] }
      expect(onSwitches).toHaveBeenLastCalledWith(held)
    }
    await waitFor(() => expect(row('Close').at(-1)).toBe('20,304'))
    expect(onAsk).not.toHaveBeenCalled()
    expect(sent.map(({ method, path }) => `${method} ${path}`)).toEqual([SPOT, STRADDLE])
  })

  it('says at the switch of the levels what they are, and why there are none', () => {
    const { put } = linesTab()
    expect(screen.getByText(/^Marks from 14 March 2023 alone, and no force: no path knows a level\./)).toBeInTheDocument()
    const charts = PICTURE.charts.map((chart) => (chart.pivots ? { ...chart, pivots: null, missing: { pivots: 'day_before_not_held' } } : chart))
    act(() => put({ picture: { ...PICTURE, charts } as PictureAnswer }))
    expect(screen.getByText('No levels: the day before this one is not held.')).toBeInTheDocument()
    expect(screen.queryByText(/^Marks from/)).toBeNull()
  })

  it('says why no trace is drawn in the first hour', () => {
    const { put } = linesTab()
    expect(screen.getByText('None yet: it begins 60 minutes after the start.')).toBeInTheDocument()
    act(() => put({ picture: { ...PICTURE, ago: { ...PICTURE.ago, from_ts: THREE } } }))
    expect(screen.queryByText('None yet: it begins 60 minutes after the start.')).toBeNull()
  })
})
