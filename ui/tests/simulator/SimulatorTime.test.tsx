import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import type { NewReplay } from '../../src/api/types/replay'
import { GRID, SECOND, T0, at } from '../replay/fixtures'
import { controls, openedReply } from '../replay/page'
import { bookOf, leg, simRoutes, simState, simulate } from './page'

vi.mock('lightweight-charts', async () => (await import('../replay/lightweightCharts')).fakeCharts())

const DAY_MS = 86_400_000
const STARTED_AT = 7_200
const STEPS: readonly (readonly [string, number])[] = [
  ['Back one minute', -60],
  ['Back 5 minutes', -300],
  ['Back 15 minutes', -900],
  ['Back 30 minutes', -1_800],
  ['Back one hour', -3_600],
  ['On one minute', 60],
  ['On 5 minutes', 300],
  ['On 15 minutes', 900],
  ['On 30 minutes', 1_800],
  ['On one hour', 3_600],
]
const EARLIER_GRID = { ...GRID, first_ts: GRID.first_ts - DAY_MS, last_ts: GRID.last_ts - DAY_MS, gaps: [] }

function timeBar() {
  return screen.getByRole('group', { name: 'Time' })
}

function lastSeek(sent: Parameters<typeof controls>[0]) {
  return controls(sent).filter((each) => (each as { action: string }).action === 'seek').at(-1)
}

function openedFor(body: unknown) {
  const asked = body as NewReplay
  return Response.json(asked.date === '2026-10-28' ? openedReply('r1', { grid: EARLIER_GRID }) : openedReply(), { status: 201 })
}

describe('the simulator time bar', () => {
  it('moves the replay to the second each step names', async () => {
    const { sent } = await simulate(simRoutes(), simState(STARTED_AT))
    let expected = at(STARTED_AT)
    for (const [name, seconds] of STEPS) {
      expected += seconds * SECOND
      await userEvent.click(within(timeBar()).getByRole('button', { name }))
      await waitFor(() => expect(lastSeek(sent)).toEqual({ action: 'seek', ts: expected }))
    }
  })

  it('moves to the start and the end of the day', async () => {
    const { sent } = await simulate(simRoutes(), simState(STARTED_AT))
    await userEvent.click(within(timeBar()).getByRole('button', { name: 'To the end of the day' }))
    await waitFor(() => expect(lastSeek(sent)).toEqual({ action: 'seek', ts: GRID.last_ts }))
    await userEvent.click(within(timeBar()).getByRole('button', { name: 'To the start of the day' }))
    await waitFor(() => expect(lastSeek(sent)).toEqual({ action: 'seek', ts: T0 }))
  })

  it('moves to the second typed in the time picker, in IST', async () => {
    const { sent } = await simulate(simRoutes(), simState(STARTED_AT))
    const picker = within(timeBar()).getByLabelText('Time')
    fireEvent.change(picker, { target: { value: '10:15:30' } })
    fireEvent.blur(picker)
    await waitFor(() => expect(lastSeek(sent)).toEqual({ action: 'seek', ts: at(3_630) }))
  })

  it('plays and pauses, and sets the speed', async () => {
    const { sent, send } = await simulate(simRoutes(), simState(STARTED_AT))
    await userEvent.click(within(timeBar()).getByRole('button', { name: 'Autoplay' }))
    await waitFor(() => expect(controls(sent).at(-1)).toEqual({ action: 'play' }))
    send(['state', simState(STARTED_AT + 1, undefined, { playing: true })])
    await userEvent.click(within(timeBar()).getByRole('button', { name: 'Pause' }))
    await waitFor(() => expect(controls(sent).at(-1)).toEqual({ action: 'pause' }))
    await userEvent.click(within(within(timeBar()).getByRole('group', { name: 'Speed' })).getByRole('button', { name: '10x' }))
    await waitFor(() => expect(controls(sent).at(-1)).toEqual({ action: 'speed', speed: 10 }))
  })

  it('opens the day before at the same time of day, and offers no day after the last', async () => {
    const { sent } = await simulate(simRoutes({ 'POST /api/v1/replays': openedFor }), simState(STARTED_AT))
    expect(within(timeBar()).getByRole('button', { name: 'On one day' })).toBeDisabled()
    await userEvent.click(within(timeBar()).getByRole('button', { name: 'Back one day' }))
    await waitFor(() =>
      expect(sent.filter((each) => each.method === 'POST' && each.path === '/api/v1/replays').map((each) => each.body)).toEqual([
        { date: '2026-10-29', underlying: 'NIFTY' },
        { date: '2026-10-28', underlying: 'NIFTY' },
      ]),
    )
    await waitFor(() => expect(lastSeek(sent)).toEqual({ action: 'seek', ts: at(STARTED_AT) - DAY_MS }))
  })

  it('asks before another day takes the book with it, and stays when told to', async () => {
    const { sent } = await simulate(simRoutes({ 'POST /api/v1/replays': openedFor }), simState(STARTED_AT, bookOf(STARTED_AT, [leg()])))
    await userEvent.click(within(timeBar()).getByRole('button', { name: 'Back one day' }))
    const asked = await screen.findByRole('alertdialog', { name: 'Open 2026-10-28?' })
    expect(asked).toHaveTextContent('Export')
    await userEvent.click(within(asked).getByRole('button', { name: 'Stay on this day' }))
    expect(sent.filter((each) => each.method === 'POST' && each.path === '/api/v1/replays')).toHaveLength(1)
    await userEvent.click(within(timeBar()).getByRole('button', { name: 'Back one day' }))
    await userEvent.click(within(await screen.findByRole('alertdialog')).getByRole('button', { name: 'Open 2026-10-28' }))
    await waitFor(() => expect(sent.filter((each) => each.method === 'POST' && each.path === '/api/v1/replays')).toHaveLength(2))
  })

  it('opens the day picked in the date picker at the same time of day (Q121)', async () => {
    const { sent } = await simulate(simRoutes({ 'POST /api/v1/replays': openedFor }), simState(STARTED_AT))
    await userEvent.selectOptions(within(timeBar()).getByLabelText('Date'), '2026-10-28')
    await waitFor(() => expect(sent.filter((each) => each.path === '/api/v1/replays' && each.method === 'POST')).toHaveLength(2))
    await waitFor(() => expect(lastSeek(sent)).toEqual({ action: 'seek', ts: at(STARTED_AT) - DAY_MS }))
  })

  it('opens the day after at the same time of day (Q121)', async () => {
    const path = '/simulator?date=2026-10-28&underlying=NIFTY'
    const { sent } = await simulate(simRoutes({ 'POST /api/v1/replays': openedFor }), simState(STARTED_AT, undefined, { ts: at(STARTED_AT) - DAY_MS }), path)
    await userEvent.click(within(timeBar()).getByRole('button', { name: 'On one day' }))
    await waitFor(() =>
      expect(sent.filter((each) => each.method === 'POST' && each.path === '/api/v1/replays').map((each) => each.body)).toEqual([
        { date: '2026-10-28', underlying: 'NIFTY' },
        { date: '2026-10-29', underlying: 'NIFTY' },
      ]),
    )
    await waitFor(() => expect(lastSeek(sent)).toEqual({ action: 'seek', ts: at(STARTED_AT) }))
  })

  it('asks before the date picker’s day takes the book with it (Q121)', async () => {
    const { sent } = await simulate(simRoutes({ 'POST /api/v1/replays': openedFor }), simState(STARTED_AT, bookOf(STARTED_AT, [leg()])))
    await userEvent.selectOptions(within(timeBar()).getByLabelText('Date'), '2026-10-28')
    expect(await screen.findByRole('alertdialog', { name: 'Open 2026-10-28?' })).toBeInTheDocument()
    expect(sent.filter((each) => each.method === 'POST' && each.path === '/api/v1/replays')).toHaveLength(1)
  })
})
