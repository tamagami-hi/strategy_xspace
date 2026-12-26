import { screen } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { json } from '../pages/admin/serve'
import { GRID, state, stubFrames } from './fixtures'
import { resetCharts } from './lightweightCharts'
import { DAY, openedReply, replayRoutes, sender, watch } from './page'

vi.mock('lightweight-charts', async () => (await import('./lightweightCharts')).fakeCharts())

const LINK = { name: 'What if, from this minute' }

function query() {
  return Object.fromEntries(new URL(String(screen.getByRole('link', LINK).getAttribute('href')), 'http://x').searchParams)
}

describe('the link from a replay to What if', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('names the day and the minute watched, by the second on a day of seconds', async () => {
    const frames = stubFrames()
    const { stream } = await watch()
    sender(stream, frames)(['state', state(35 * 60 + 40)])
    expect(query()).toEqual({ underlying: 'NIFTY', date: DAY, minute: '09:50', source: 'seconds' })
  })

  it('names no data on a day of candles, which is what What if takes by itself', async () => {
    const candles = { source: 'candles', grid: { ...GRID, step_seconds: 60 }, candles: { files: [], refused_frames: {}, no_chain: null } }
    await watch(undefined, replayRoutes({ 'POST /api/v1/replays': json(openedReply('r1', candles), 201) }))
    expect(query()).toEqual({ underlying: 'NIFTY', date: DAY, minute: '09:15' })
  })

  it('is not there on a day without an option chain, where no premium can be drawn', async () => {
    await watch(undefined, replayRoutes({ 'POST /api/v1/replays': json(openedReply('r1', { chain: null }), 201) }))
    expect(screen.queryByRole('link', LINK)).not.toBeInTheDocument()
  })
})
