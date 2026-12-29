import { act, fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { type Later, type Route, held } from '../pages/admin/serve'
import { GRID, SECOND, T0, at, event, fill, state, stubFrames } from './fixtures'
import { chartOf, resetCharts } from './lightweightCharts'
import { PATH, controls, replayRoutes, sender, seriesRead, watch, watchWithTheStraddle } from './page'

vi.mock('lightweight-charts', async () => (await import('./lightweightCharts')).fakeCharts())

const TARGET = at(7200)
const CONTROL = 'POST /api/v1/replays/r1/control'

function seekTo(ts: number) {
  const slider = screen.getByRole('slider', { name: 'Seek' })
  fireEvent.change(slider, { target: { value: String(ts) } })
  fireEvent.pointerUp(slider)
}

async function watched(routes: Record<string, Route> = {}) {
  const frames = stubFrames()
  const { sent, stream } = await watch(PATH, replayRoutes(routes))
  return { sent, send: sender(stream, frames) }
}

function refusing(action: string): Route {
  return (body) =>
    (body as { action: string }).action === action
      ? Response.json({ error: { code: 'not_found', message: 'the replay has closed' } }, { status: 404 })
      : Response.json({ state: {} })
}

function listed() {
  return within(screen.getByRole('list', { name: 'Events' })).getAllByRole('button')
}

describe('moving through the day', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('a seek pauses, moves and resumes if it was playing, and reads nothing again', async () => {
    const { sent, send } = await watched()
    send(['state', state(5)])
    seekTo(TARGET)
    await waitFor(() => expect(controls(sent).at(-1)).toEqual({ action: 'play' }))
    expect(controls(sent)).toEqual([{ action: 'pause' }, { action: 'seek', ts: TARGET }, { action: 'play' }])
    expect(seriesRead(sent)).toHaveLength(1)
  })

  it('a seek while paused neither pauses nor resumes', async () => {
    const { sent, send } = await watched()
    send(['state', state(5, { playing: false })])
    seekTo(TARGET)
    await waitFor(() => expect(controls(sent)).toEqual([{ action: 'seek', ts: TARGET }]))
  })

  it('drops the fills, the events and the gaps past a seek back from the chart and the list, and the end of the day', async () => {
    const frames = stubFrames()
    const { stream, sent } = await watchWithTheStraddle()
    const send = sender(stream, frames)
    send(
      ['fill', fill(3)],
      ['fill', fill(50)],
      ['event', event(51)],
      ['gap', { from_ts: at(55), to_ts: at(57) }],
      ['end', { summary: { net_pnl: { value: 1, n: 1, unit: 'paise' } } }],
      ['state', state(60, { playing: false })],
    )
    await waitFor(() => expect(chartOf('NIFTY spot').data()).not.toEqual([]))
    expect(listed()).toHaveLength(4)
    expect(screen.getByRole('status', { name: 'End of the day' })).toBeInTheDocument()
    seekTo(at(5))
    await waitFor(() => expect(controls(sent)).toEqual([{ action: 'seek', ts: at(5) }]))
    await waitFor(() => expect(listed()).toHaveLength(1))
    expect(screen.queryByRole('status', { name: 'End of the day' })).not.toBeInTheDocument()
    expect(chartOf('NIFTY spot').marks()).toHaveLength(1)
  })

  it('resumes and says so when the seek fails, dropping nothing for a move that was not made', async () => {
    const frames = stubFrames()
    const { stream, sent } = await watchWithTheStraddle({ [CONTROL]: refusing('seek') })
    sender(stream, frames)(['fill', fill(50)], ['state', state(60)])
    seekTo(at(5))
    await waitFor(() => expect(controls(sent).at(-1)).toEqual({ action: 'play' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('the replay has closed')
    expect(listed()).toHaveLength(1)
  })

  it('forgets an old problem when it moves again', async () => {
    let refused = 0
    const route: Route = (body) => {
      refused += 1
      return refused === 1 ? refusing('seek')(body) : Response.json({ state: {} })
    }
    const { sent, send } = await watched({ [CONTROL]: route })
    send(['state', state(5, { playing: false })])
    seekTo(TARGET)
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    seekTo(TARGET + SECOND)
    await waitFor(() => expect(controls(sent)).toHaveLength(2))
    await waitFor(() => expect(screen.queryByRole('alert')).not.toBeInTheDocument())
  })

  it('does not seek on every step of a drag, only where it is let go', async () => {
    const { sent } = await watched()
    const slider = screen.getByRole('slider', { name: 'Seek' })
    fireEvent.change(slider, { target: { value: String(at(100)) } })
    fireEvent.change(slider, { target: { value: String(TARGET) } })
    expect(controls(sent)).toEqual([])
    fireEvent.pointerUp(slider)
    await waitFor(() => expect(controls(sent)).toEqual([{ action: 'seek', ts: TARGET }]))
  })

  it('takes the last of two quick seeks, pausing and resuming once', async () => {
    const next = TARGET + 60 * SECOND
    const { sent, send } = await watched()
    send(['state', state(5)])
    seekTo(TARGET)
    seekTo(next)
    await waitFor(() => expect(controls(sent).at(-1)).toEqual({ action: 'play' }))
    const actions = controls(sent).map((each) => (each as { action: string }).action)
    expect(actions.filter((action) => action === 'pause')).toHaveLength(1)
    expect(actions.filter((action) => action === 'play')).toHaveLength(1)
    expect(controls(sent)).toContainEqual({ action: 'seek', ts: next })
  })

  it.each([
    ['On one minute', 5, 65],
    ['On five minutes', 5, 305],
    ['Back one minute', 400, 340],
    ['Back five minutes', 400, 100],
    ['Back five minutes', 20, 0],
    ['On five minutes', 22_490, 22_500],
  ])('goes %s from second %i to second %i of the day', async (name, from, to) => {
    const { sent, send } = await watched()
    send(['state', state(from, { playing: false })])
    await userEvent.click(screen.getByRole('button', { name }))
    await waitFor(() => expect(controls(sent)).toEqual([{ action: 'seek', ts: at(to) }]))
    expect(at(to)).toBeGreaterThanOrEqual(T0)
    expect(at(to)).toBeLessThanOrEqual(GRID.last_ts)
  })

  it('counts presses from where the last one goes, though no state has come back yet', async () => {
    const { sent, send } = await watched()
    send(['state', state(5, { playing: false })])
    const on = screen.getByRole('button', { name: 'On one minute' })
    for (const [presses, to] of [[1, 65], [2, 125], [3, 185]]) {
      await userEvent.click(on)
      await waitFor(() => expect(controls(sent)).toHaveLength(presses))
      expect(controls(sent).at(-1)).toEqual({ action: 'seek', ts: at(to) })
    }
  })

  it('counts from the second shown again once the replay was told something else', async () => {
    const { sent, send } = await watched()
    send(['state', state(5, { playing: false })])
    await userEvent.click(screen.getByRole('button', { name: 'On one minute' }))
    await waitFor(() => expect(controls(sent)).toHaveLength(1))
    await userEvent.click(screen.getByRole('button', { name: 'Play' }))
    await waitFor(() => expect(controls(sent)).toHaveLength(2))
    send(['state', state(300, { playing: false })])
    await screen.findByText('09:20:00', { selector: '[role="timer"] *, [role="timer"]' })
    await userEvent.click(screen.getByRole('button', { name: 'Back one minute' }))
    await waitFor(() => expect(controls(sent).at(-1)).toEqual({ action: 'seek', ts: at(240) }))
  })

  it('counts the next press from where the last one went while it plays on, until a state comes back', async () => {
    const { sent, send } = await watched()
    send(['state', state(5)])
    const on = screen.getByRole('button', { name: 'On one minute' })
    await userEvent.click(on)
    await waitFor(() => expect(controls(sent)).toHaveLength(3))
    await userEvent.click(on)
    await waitFor(() => expect(controls(sent)).toHaveLength(6))
    expect(controls(sent).slice(3)).toEqual([{ action: 'pause' }, { action: 'seek', ts: at(125) }, { action: 'play' }])
    send(['state', state(300)])
    await userEvent.click(on)
    await waitFor(() => expect(controls(sent)).toHaveLength(9))
    expect(controls(sent)).toContainEqual({ action: 'seek', ts: at(360) })
  })

  it('counts from where the last press went though the replay was paused before a state came back', async () => {
    const { sent, send } = await watched()
    send(['state', state(5)])
    await userEvent.click(screen.getByRole('button', { name: 'On one minute' }))
    await waitFor(() => expect(controls(sent)).toHaveLength(3))
    await userEvent.click(screen.getByRole('button', { name: 'Pause' }))
    await userEvent.click(screen.getByRole('button', { name: 'On one minute' }))
    await waitFor(() => expect(controls(sent)).toContainEqual({ action: 'seek', ts: at(125) }))
  })

  it('counts from the second shown after a move that was refused', async () => {
    const { sent, send } = await watched({ [CONTROL]: refusing('seek') })
    send(['state', state(5, { playing: false })])
    const on = screen.getByRole('button', { name: 'On one minute' })
    await userEvent.click(on)
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    await userEvent.click(on)
    await waitFor(() => expect(controls(sent)).toHaveLength(2))
    expect(controls(sent).at(-1)).toEqual({ action: 'seek', ts: at(65) })
  })

  it('counts from the last move that was made when the one after it is refused', async () => {
    const first = held()
    const answers: (Route | Later)[] = [first.route, refusing('seek')]
    const route: Later = async (body) => (answers.shift() ?? refusing('nothing'))(body)
    const frames = stubFrames()
    const { sent, stream } = await watch(PATH, replayRoutes({ [CONTROL]: route }))
    sender(stream, frames)(['state', state(5, { playing: false })])
    const on = screen.getByRole('button', { name: 'On one minute' })
    await userEvent.click(on)
    await userEvent.click(on)
    first.answer({ state: {} })
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    await userEvent.click(on)
    await waitFor(() => expect(controls(sent)).toHaveLength(3))
    expect(controls(sent)).toEqual([65, 125, 125].map((second) => ({ action: 'seek', ts: at(second) })))
  })

  it('shows the end of the day though it comes before the answer to the seek, until a seek back', async () => {
    const first = held()
    const answers: (Route | Later)[] = [first.route]
    const route: Later = async (body) => (answers.shift() ?? refusing('nothing'))(body)
    const frames = stubFrames()
    const { sent, stream } = await watch(PATH, replayRoutes({ [CONTROL]: route }))
    seekTo(GRID.last_ts)
    await waitFor(() => expect(controls(sent)).toHaveLength(1))
    sender(stream, frames)(
      ['state', { ...state(5, { playing: false }), ts: GRID.last_ts }],
      ['end', { summary: { net_pnl: { value: 1, n: 1, unit: 'paise' } } }],
    )
    const ended = { name: 'End of the day' }
    expect(await screen.findByRole('status', ended)).toBeInTheDocument()
    await act(async () => first.answer({ state: {} }))
    expect(screen.getByRole('status', ended)).toBeInTheDocument()
    seekTo(at(5))
    await waitFor(() => expect(screen.queryByRole('status', ended)).not.toBeInTheDocument())
  })

  it('goes to the second of an event that is pressed, and keeps it in the list', async () => {
    const frames = stubFrames()
    const { stream, sent } = await watchWithTheStraddle()
    sender(stream, frames)(['fill', fill(50)], ['event', event(80)], ['state', state(90, { playing: false })])
    await userEvent.click(await screen.findByRole('button', { name: /^09:15:50, Sold 65 NIFTY 25,000 CE at ₹101.70, / }))
    await waitFor(() => expect(controls(sent)).toEqual([{ action: 'seek', ts: at(50) }]))
    await waitFor(() => expect(listed()).toHaveLength(1))
    expect(listed()[0]).toHaveTextContent('Sold 65 NIFTY 25,000 CE at ₹101.70')
  })
})

describe('moving by the keys', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('plays at Space while paused, and pauses while playing', async () => {
    const { sent, send } = await watched()
    send(['state', state(5, { playing: false })])
    fireEvent.keyDown(document.body, { key: ' ' })
    await waitFor(() => expect(controls(sent)).toEqual([{ action: 'play' }]))
    send(['state', state(6)])
    fireEvent.keyDown(document.body, { key: ' ' })
    await waitFor(() => expect(controls(sent)).toEqual([{ action: 'play' }, { action: 'pause' }]))
  })

  it.each([
    ['ArrowRight', false, 101],
    ['ArrowLeft', false, 99],
    ['ArrowRight', true, 160],
    ['ArrowLeft', true, 40],
  ])('goes at %s, with Shift %s, from second 100 to second %i', async (key, shiftKey, to) => {
    const { sent, send } = await watched()
    send(['state', state(100, { playing: false })])
    fireEvent.keyDown(document.body, { key, shiftKey })
    await waitFor(() => expect(controls(sent)).toEqual([{ action: 'seek', ts: at(to) }]))
  })

  it('leaves the keys to the security search while it is typed in', async () => {
    const { sent, send } = await watched()
    send(['state', state(5, { playing: false })])
    await userEvent.selectOptions(screen.getByLabelText('Chart of'), 'security')
    await userEvent.type(screen.getByLabelText('Find a security'), 'A {ArrowLeft}')
    expect(screen.getByLabelText('Find a security')).toHaveValue('A ')
    expect(controls(sent)).toEqual([])
  })

  it('leaves the keys to the option chain while it is open', async () => {
    const { sent, send } = await watched()
    send(['state', state(5, { playing: false })])
    await userEvent.click(screen.getByRole('button', { name: 'Show the option chain' }))
    const chain = screen.getByRole('dialog', { name: 'The option chain at this second' })
    fireEvent.keyDown(chain, { key: 'ArrowRight' })
    fireEvent.keyDown(chain, { key: ' ' })
    expect(controls(sent)).toEqual([])
    await userEvent.click(within(chain).getByRole('button', { name: 'Close' }))
    fireEvent.keyDown(document.body, { key: 'ArrowRight' })
    await waitFor(() => expect(controls(sent)).toEqual([{ action: 'seek', ts: at(6) }]))
  })
})
