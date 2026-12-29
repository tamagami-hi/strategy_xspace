import { act, fireEvent, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { ReplayState } from '../../src/api/types/replay'
import type { Later, Route } from '../pages/admin/serve'
import { GRID, at, state, stubFrames } from './fixtures'
import { resetCharts } from './lightweightCharts'
import { CONTROL, PATH, controls, replayRoutes, sender, standIn, watch } from './page'

vi.mock('lightweight-charts', async () => (await import('./lightweightCharts')).fakeCharts())

const [PLAY, PAUSE] = [{ action: 'play' }, { action: 'pause' }]
const ENDED = { name: 'End of the day' }
const REFUSED = { error: { code: 'not_found', message: 'the replay has closed' } }

const seek = (seconds: number) => ({ action: 'seek', ts: at(seconds) })
const on = () => userEvent.click(screen.getByRole('button', { name: 'On one minute' }))
const press = (name: string) => userEvent.click(screen.getByRole('button', { name }))

async function shown(start: ReplayState, route: Route | Later) {
  const frames = stubFrames()
  const { sent, stream } = await watch(PATH, replayRoutes({ [CONTROL]: route }))
  const send = sender(stream, frames)
  send(['state', start])
  return { sent, send, told: (count: number) => waitFor(() => expect(controls(sent)).toHaveLength(count)) }
}

async function prompt(start: ReplayState) {
  const server = standIn(start)
  return { ...(await shown(start, server.route)), published: server.published }
}

async function slow(start: ReplayState) {
  const server = standIn(start)
  const waiting: ((refused: boolean) => void)[] = []
  const route: Later = (body) =>
    new Promise((resolve) => {
      waiting.push((refused) => resolve(refused ? Response.json(REFUSED, { status: 404 }) : server.route(body)))
    })
  const answered = (refused: boolean) => act(async () => waiting.shift()?.(refused))
  return { ...(await shown(start, route)), answer: () => answered(false), refuse: () => answered(true) }
}

describe('a jump whose states come late', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('is counted from where the last one went while the states before it still come in, one after the other', async () => {
    const { sent, send, told, published } = await prompt(state(5))
    await on()
    await told(3)
    expect(controls(sent)).toEqual([PAUSE, seek(65), PLAY])
    await on()
    await told(6)
    expect(controls(sent).slice(3)).toEqual([PAUSE, seek(125), PLAY])
    const late = [...published]
    let to = 125
    for (const old of late.slice(0, 4)) {
      send(['state', old])
      const count = controls(sent).length
      await on()
      to += 60
      await waitFor(() => expect(controls(sent)).toContainEqual(seek(to)))
      await waitFor(() => expect(controls(sent).at(-1)).toEqual(PLAY))
      expect(controls(sent).length).toBeGreaterThan(count)
    }
    send(['state', state(900, { chain_version: 99 })])
    await on()
    await waitFor(() => expect(controls(sent)).toContainEqual(seek(960)))
  })

  it('back is counted from where the last one went though the replay has played past where it came from', async () => {
    const { sent, send, told } = await prompt(state(100))
    await press('Back one minute')
    await told(3)
    expect(controls(sent)).toContainEqual(seek(40))
    send(['state', state(160, { chain_version: 9 })])
    await press('Back one minute')
    await told(6)
    expect(controls(sent).slice(3)).toEqual([PAUSE, seek(100), PLAY])
  })

  it('counts from the second shown after a jump that was refused', async () => {
    const { sent, told, refuse } = await slow(state(5, { playing: false }))
    await on()
    await refuse()
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    await on()
    await told(2)
    expect(controls(sent)).toEqual([seek(65), seek(65)])
  })

  it('counts from the last jump that was made when the one after it is refused', async () => {
    const { sent, told, answer, refuse } = await slow(state(5, { playing: false }))
    await on()
    await on()
    await answer()
    await told(2)
    await refuse()
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    await on()
    await told(3)
    expect(controls(sent)).toEqual([seek(65), seek(125), seek(125)])
  })
})

describe('play and pause whose states come late', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('stays paused at a jump right after Pause, which is sent once the pause is answered', async () => {
    const { sent, told, answer } = await slow(state(5))
    await press('Pause')
    await on()
    await told(1)
    await answer()
    await told(2)
    await answer()
    await on()
    await told(3)
    await answer()
    expect(controls(sent)).toEqual([PAUSE, seek(65), seek(125)])
  })

  it('stays paused at a jump after a pause that is answered but not yet shown', async () => {
    const { sent, told } = await prompt(state(5))
    await press('Pause')
    await told(1)
    await on()
    await told(2)
    expect(controls(sent)).toEqual([PAUSE, seek(65)])
  })

  it('plays on at a jump right after Play', async () => {
    const { sent, told, answer } = await slow(state(5, { playing: false }))
    await press('Play')
    await on()
    for (const count of [1, 2, 3, 4]) {
      await told(count)
      await answer()
    }
    expect(controls(sent)).toEqual([PLAY, PAUSE, seek(65), PLAY])
  })

  it('stays paused when Pause is pressed while a jump is on its way', async () => {
    const { sent, told, answer } = await slow(state(5))
    await on()
    await answer()
    await told(2)
    await press('Pause')
    await answer()
    await told(3)
    await answer()
    expect(controls(sent)).toEqual([PAUSE, seek(65), PAUSE])
  })

  it('plays on at a jump after a pause that was refused', async () => {
    const { sent, told, answer, refuse } = await slow(state(5))
    await press('Pause')
    await refuse()
    expect(await screen.findByRole('alert')).toBeInTheDocument()
    await on()
    for (const count of [2, 3, 4]) {
      await told(count)
      await answer()
    }
    expect(controls(sent)).toEqual([PAUSE, PAUSE, seek(65), PLAY])
  })
})

describe('the end of the day that comes before the answer to the seek', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('stays, until a seek back', async () => {
    const { sent, send, told, answer } = await slow(state(5, { playing: false }))
    const slider = screen.getByRole('slider', { name: 'Seek' })
    const seekTo = (ts: number) => {
      fireEvent.change(slider, { target: { value: String(ts) } })
      fireEvent.pointerUp(slider)
    }
    seekTo(GRID.last_ts)
    await told(1)
    send(
      ['state', { ...state(5, { playing: false, chain_version: 2 }), ts: GRID.last_ts }],
      ['end', { summary: { net_pnl: { value: 1, n: 1, unit: 'paise' } } }],
    )
    expect(await screen.findByRole('status', ENDED)).toBeInTheDocument()
    await answer()
    expect(screen.getByRole('status', ENDED)).toBeInTheDocument()
    seekTo(at(5))
    await told(2)
    await answer()
    expect(screen.queryByRole('status', ENDED)).not.toBeInTheDocument()
    expect(controls(sent)).toEqual([{ action: 'seek', ts: GRID.last_ts }, seek(5)])
  })
})
