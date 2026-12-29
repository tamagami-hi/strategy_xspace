import { cleanup, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { LiveStatus } from '../../../src/api/types/live'
import type { WhatIfOffer } from '../../../src/api/types/whatif'
import { replayStore } from '../../../src/replay/replayStore'
import { CLOSED, LIVE, NO_SESSION, TODAY, WAITING, at, snapshot } from '../../whatif/live/statuses'
import { RANKED } from '../../whatif/madePicture'
import { changes, json } from '../admin/serve'
import { THE_OFFER, THE_SETTING, names, pictureOf, startAndDraw, stateAt, versionsShown } from './desk'
import { dataLine, liveOpened, startLive, visitLive } from './liveDesk'

vi.mock('../../../src/whatif/WhatIfChart', () => import('../../whatif/StandInChart'))
vi.mock('../../../src/pages/whatif/parts', () => ({ PARTS: [] }))

const SHUT = 'The market closed at 15:30. Live data is shut for today.'
const ARCHIVED: LiveStatus = { ...CLOSED, snapshots: [snapshot({ archive: { minutes_compared: 375, minutes_differ: 2, prices: null } })] }
const LOCKED_TODAY = { ...THE_OFFER, refused: [...THE_OFFER.refused, { day: TODAY, reason: 'locked' as const }] }
const HELD_TODAY = { ...THE_OFFER, days: { minutes: ['2021-01-29'], seconds: ['2021-01-29', TODAY] } }

beforeEach(() => {
  localStorage.clear()
  replayStore.drop()
})

function line() {
  return within(dataLine())
}

function pressed() {
  return line()
    .getAllByRole('button')
    .filter((each) => each.getAttribute('aria-pressed') === 'true')
    .map((each) => each.textContent)
}

function opens(sent: Parameters<typeof changes>[0]) {
  return changes(sent)
    .filter(({ method, path }) => method === 'POST' && path === '/api/v1/replays')
    .map(({ body }) => body)
}

describe('the end of a running day', () => {
  it('takes the switch back by itself, shuts it with its reason, and leaves the last picture', async () => {
    const { sent, say, tell, pictures } = await startLive(LIVE)
    pictures.reply = (keys) => Response.json({ ...pictureOf(keys), ranked: RANKED })
    await say(stateAt(0))
    expect(pressed()).toEqual(['Live data'])
    expect(screen.getByRole('button', { name: 'Keep this picture' })).toBeInTheDocument()
    await tell(CLOSED)
    expect(pressed()).toEqual(['Historical data', 'By the minute'])
    expect(line().getByText(SHUT)).toBeInTheDocument()
    expect(line().getByRole('button', { name: 'Live data' })).toHaveAttribute('aria-disabled', 'true')
    expect(line().getByText(`This is a snapshot of ${TODAY}.`)).toBeInTheDocument()
    expect(names()).toHaveLength(3)
    expect(versionsShown()).toEqual(['1'])
    expect(opens(sent)).toHaveLength(1)
    expect(screen.queryByRole('button', { name: 'Keep this picture' })).not.toBeInTheDocument()
  })

  it('stands as a snapshot even before the server lists it', async () => {
    const { tell } = await startLive(LIVE)
    await tell({ ...CLOSED, snapshots: [] })
    expect(line().getByText(`This is a snapshot of ${TODAY}.`)).toBeInTheDocument()
    expect(names()).toHaveLength(3)
  })

  it('has the last picture again after a reload, without a new start', async () => {
    const { sent } = await startLive(CLOSED, { opens: liveOpened(THE_SETTING, true) })
    expect(names()).toHaveLength(3)
    expect(line().getByText(`This is a snapshot of ${TODAY}.`)).toBeInTheDocument()
    expect(changes(sent).map(({ method, path, body }) => [method, path, body])).toEqual([
      ['POST', '/api/v1/replays', { date: TODAY, underlying: 'NIFTY', source: 'live' }],
    ])
  })

  it('is shown over a weekend too, and until the next live day has a picture', async () => {
    const { sent, tell } = await startLive({ ...NO_SESSION, date: '2021-02-06', snapshots: [snapshot()] }, { opens: liveOpened(THE_SETTING, true) })
    expect(line().getByText('The exchange is shut today, so there is no live data.')).toBeInTheDocument()
    await tell({ ...WAITING, date: '2021-02-08', snapshots: [snapshot()] })
    expect(names()).toHaveLength(3)
    await tell({ ...LIVE, date: '2021-02-08' })
    await waitFor(() => expect(opens(sent)).toHaveLength(2))
    expect(opens(sent)[1]).toEqual({ date: '2021-02-08', underlying: 'NIFTY', source: 'live' })
  })

  it('is not there when nobody looked before the index closed, and the page says that no picture comes any more', async () => {
    const words = 'the running day is not open: closed'
    const refuses = () => Response.json({ error: { code: 'live_not_open', message: words, details: [{ code: 'closed', words }] } }, { status: 409 })
    const { tell } = visitLive({ ...LIVE, now_ts: at('15:31'), closes_ts: at('15:40') }, { opens: refuses })
    expect(await screen.findByText('The index has closed, so no new picture is drawn today.')).toBeInTheDocument()
    await tell({ ...LIVE, now_ts: at('15:32'), closes_ts: at('15:40'), underlyings: LIVE.underlyings.map((each) => ({ ...each, minutes: 377 })) })
    expect(screen.queryByText(/undefined|not open|tried again/)).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Try again' })).not.toBeInTheDocument()
  })

  it('is opened on the next morning too, before that day has a picture of its own', async () => {
    const { sent } = await startLive({ ...WAITING, date: '2021-02-08', now_ts: at('09:01'), snapshots: [snapshot()] }, { opens: liveOpened(THE_SETTING, true) })
    expect(opens(sent)).toEqual([{ date: TODAY, underlying: 'NIFTY', source: 'live' }])
    expect(pressed()).toEqual(['Historical data', 'By the minute'])
    expect(line().getByText('Live data opens at 09:15.')).toBeInTheDocument()
    expect(line().getByText(`This is a snapshot of ${TODAY}.`)).toBeInTheDocument()
  })

  it('offers the replay once the archive holds the day, not before, and leads to it by the second', async () => {
    const { sent, tell, router } = await startLive(LIVE, {
      opens: (body) => liveOpened({ ...THE_SETTING, start_ts: at('09:47') })(body),
      'GET /api/v1/what-if/offer?underlying=NIFTY': json(HELD_TODAY),
      'DELETE /api/v1/replays/r1': () => new Response(null, { status: 204 }),
    })
    await tell(CLOSED)
    expect(line().queryByRole('button', { name: 'Open the replay' })).not.toBeInTheDocument()
    expect(line().queryByText(/ready/)).not.toBeInTheDocument()
    await tell(ARCHIVED)
    expect(line().getByText(`This is a snapshot of ${TODAY}. The replay of this day is ready.`)).toBeInTheDocument()
    expect(line().getByText('2 of its 375 minutes differ from the archive.')).toBeInTheDocument()
    await userEvent.click(line().getByRole('button', { name: 'Open the replay' }))
    await waitFor(() => expect(router.state.location.search).toMatchObject({ date: TODAY, minute: '09:47', source: 'seconds', seed: 417 }))
    expect(opens(sent)).toEqual([
      { date: TODAY, underlying: 'NIFTY', source: 'live' },
      { date: TODAY, underlying: 'NIFTY' },
    ])
    expect(screen.queryByText(/This is a snapshot/)).not.toBeInTheDocument()
  })

  it('leads to the Replay page while What if keeps the day unseen, and says so beside the button', async () => {
    const world: { offer: WhatIfOffer } = { offer: THE_OFFER }
    const { sent, tell, router } = await startLive(LIVE, { 'GET /api/v1/what-if/offer?underlying=NIFTY': () => Response.json(world.offer) })
    await tell(CLOSED)
    expect(line().queryByText(/last test/)).not.toBeInTheDocument()
    world.offer = LOCKED_TODAY
    await tell(ARCHIVED)
    expect(await line().findByText('What if on this day opens after the last test of the paths.')).toBeInTheDocument()
    await userEvent.click(line().getByRole('button', { name: 'Open the replay' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/replay'))
    expect(router.state.location.search).toEqual({ date: TODAY, underlying: 'NIFTY' })
    expect(opens(sent)).toHaveLength(1)
  })

  it('gives way to another day that is started from beside it, and is offered again without one', async () => {
    const { sent, router } = await startLive(CLOSED, { opens: (body) => liveOpened(THE_SETTING, true)(body) })
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Day' }), '2021-01-29')
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(router.state.location.search).toMatchObject({ date: '2021-01-29', seed: 417 }))
    expect(opens(sent)).toHaveLength(2)
    expect(screen.queryByText(/This is a snapshot/)).not.toBeInTheDocument()
    cleanup()
    replayStore.drop()
    visitLive(CLOSED, { path: '/what-if' })
    expect(await screen.findByRole('button', { name: `The last live picture: NIFTY, ${TODAY}` })).toBeInTheDocument()
  })
})

describe('a past day', () => {
  it('carries nothing of a live one', async () => {
    await startAndDraw()
    expect(line().queryByText(/snapshot/)).not.toBeInTheDocument()
    expect(screen.getByRole('region', { name: 'The clock' })).toBeInTheDocument()
  })
})
