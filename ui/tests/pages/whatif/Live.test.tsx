import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { LiveStatus } from '../../../src/api/types/live'
import { replayStore } from '../../../src/replay/replayStore'
import { LOST_GRACE_MS } from '../../../src/replay/stream'
import { CLOSED, FROM_THE_FILE, LIVE, NO_SESSION, OFF, STOPPED, TODAY, WAITING, at, underlying } from '../../whatif/live/statuses'
import { CATALOGUE } from '../../replay/page'
import { signedIn } from '../../support/routed'
import { type Route, changes, json } from '../admin/serve'
import { THE_OFFER, THE_SETTING, begun, names, pictureOf, settle, stateAt, visit } from './desk'
import { LIVE_LINK, dataLine, liveOpened, startLive, visitLive } from './liveDesk'

vi.mock('../../../src/whatif/WhatIfChart', () => import('../../whatif/StandInChart'))
vi.mock('../../../src/pages/whatif/parts', () => ({ PARTS: [] }))

const AGAIN = 'The live what-if began anew, as after a restart of the app. Added lines and kept pictures of before are gone, and the paths are ranked from its first picture on.'
const OPEN_LIVE = { date: TODAY, underlying: 'NIFTY', source: 'live' }

beforeEach(() => {
  localStorage.clear()
  replayStore.drop()
})

function choice(name: string) {
  return within(dataLine()).getByRole('button', { name })
}

function isChosen(name: string) {
  return choice(name).getAttribute('aria-pressed') === 'true'
}

async function lostForGood({ stream, frames }: Awaited<ReturnType<typeof startLive>>) {
  vi.useFakeTimers({ shouldAdvanceTime: true })
  act(() => stream.fail())
  act(() => frames.run())
  await act(() => vi.advanceTimersByTimeAsync(LOST_GRACE_MS + 1_000))
  vi.useRealTimers()
}

function calls(sent: { method: string; path: string; body: unknown }[]) {
  return changes(sent as never).map(({ method, path, body }) => [method, path, body])
}

describe('the switch', () => {
  it('stands at historical data by the minute, and goes live with one press', async () => {
    const { sent, router } = visitLive(LIVE, { path: '/what-if' })
    await screen.findByRole('combobox', { name: 'Day' })
    expect([isChosen('Historical data'), isChosen('Live data'), isChosen('By the second'), isChosen('By the minute')]).toEqual([true, false, false, true])
    expect(calls(sent)).toEqual([])
    await userEvent.click(choice('Live data'))
    await screen.findAllByRole('region', { name: /^Chart 1 of/ })
    expect(calls(sent)).toEqual([
      ['POST', '/api/v1/replays', OPEN_LIVE],
      ['PUT', '/api/v1/replays/r1/what-if', {}],
    ])
    expect(router.state.location.search).toEqual({ data: 'live', underlying: 'NIFTY' })
    expect([isChosen('Historical data'), isChosen('Live data')]).toEqual([false, true])
    expect(within(dataLine()).queryByRole('button', { name: 'By the second' })).not.toBeInTheDocument()
  })

  it.each([
    ['off', OFF, 'Live data is off.'],
    ['no session today', NO_SESSION, 'The exchange is shut today, so there is no live data.'],
    ['closed for today', { ...CLOSED, snapshots: [] }, 'The market closed at 15:30. Live data is shut for today.'],
  ])('is shut when live data is %s, and says why beside it', async (_, status, why) => {
    const { sent, router } = visitLive(status, { path: '/what-if' })
    expect(await screen.findByText(why)).toBeInTheDocument()
    expect(choice('Live data')).toHaveAttribute('aria-disabled', 'true')
    await userEvent.click(choice('Live data'))
    await settle()
    expect(calls(sent)).toEqual([])
    expect(router.state.location.search).toEqual({})
  })

  it('names the settings to an admin behind a press, below the line, and never a value', async () => {
    visitLive({ ...OFF, unusable_settings: [{ name: 'SSP_LIVE_TOKEN_TOTP_SEED', why: 'it is not base32' }] }, { path: '/what-if' })
    const line = within(await screen.findByRole('group', { name: 'The data' }))
    expect(await line.findByText('2 settings are missing, 1 cannot be used.')).toBeInTheDocument()
    expect(document.body).not.toHaveTextContent('SSP_LIVE')
    const which = line.getByRole('button', { name: 'Which?' })
    expect(which).toHaveAttribute('aria-expanded', 'false')
    await userEvent.click(which)
    const listed = line.getByRole('list', { name: 'What is to be known of the live data' })
    expect(within(listed).getAllByRole('listitem').map((each) => each.textContent)).toEqual([
      'SSP_LIVE_TOKEN_URL is missing',
      'SSP_LIVE_KITE_API_KEY is missing',
      'SSP_LIVE_TOKEN_TOTP_SEED cannot be used: it is not base32',
    ])
    await userEvent.click(which)
    expect(line.queryByRole('list')).not.toBeInTheDocument()
  })

  it('tells a plain user that it is off, and nothing of settings', async () => {
    visitLive(OFF, { path: '/what-if', 'GET /api/v1/auth/me': signedIn('user') })
    expect(await screen.findByText('Live data is off.')).toBeInTheDocument()
    await settle()
    expect(screen.queryByText(/setting/)).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Which?' })).not.toBeInTheDocument()
  })

  it('says so when the server cannot tell where live data stands, and history goes on', async () => {
    visit('/what-if', { 'GET /api/v1/live/status': () => new Response(null, { status: 500 }) })
    await screen.findByRole('combobox', { name: 'Day' })
    expect(await within(dataLine()).findByText('Where the live data stands could not be read.')).toBeInTheDocument()
    expect(choice('Live data')).toHaveAttribute('aria-disabled', 'true')
  })

  it('goes back to the historical picture that was open while live data was still waited for', async () => {
    const visited = visitLive(WAITING, { path: '/what-if?underlying=NIFTY&date=2021-01-28&minute=09:45', opens: liveOpened() })
    await begun(visited)
    await userEvent.click(choice('Live data'))
    expect(names).toThrow()
    expect(screen.getByText("Waiting for the day's access token, due at 08:32.")).toBeInTheDocument()
    await userEvent.click(choice('Historical data'))
    await waitFor(() => expect(names()).toHaveLength(3))
    expect(visited.router.state.location.search).toMatchObject({ date: '2021-01-28', minute: '09:45', seed: 417 })
    expect(calls(visited.sent).filter(([method, path]) => method === 'POST' && path === '/api/v1/replays')).toHaveLength(1)
  })
})

describe('the address of the running day', () => {
  const [first] = CATALOGUE.underlyings
  const other = { 'GET /api/v1/market/underlyings': json({ underlyings: [{ ...first, name: 'BANKEX' }, ...CATALOGUE.underlyings] }) }

  it('names the index that is shown, where live data is not kept for the one that history stood at', async () => {
    const offer = { 'GET /api/v1/what-if/offer?underlying=BANKEX': json({ ...THE_OFFER, underlying: 'BANKEX' }) }
    const { router } = visitLive(LIVE, { path: '/what-if', ...other, ...offer })
    await waitFor(() => expect(screen.getByRole('combobox', { name: 'Underlying' })).toHaveValue('BANKEX'))
    await waitFor(() => expect(choice('Live data')).not.toHaveAttribute('aria-disabled', 'true'))
    await userEvent.click(choice('Live data'))
    await screen.findAllByRole('region', { name: /^Chart 1 of/ })
    expect(screen.getByRole('combobox', { name: 'Underlying' })).toHaveValue('NIFTY')
    expect(router.state.location.search).toEqual({ data: 'live', underlying: 'NIFTY' })
  })
})

describe('the running day', () => {
  it('says since when, how old the last price is, where it came from, and how many minutes are missing', async () => {
    const { tell } = await startLive({ ...LIVE, underlyings: [underlying('NIFTY', { missing_minutes: [at('09:31'), at('09:32')] })] })
    const line = within(dataLine())
    expect(line.getByText('Live since 09:10.')).toBeInTheDocument()
    expect(line.getByText('Last price at 09:45:08, 2 seconds old, from the line.')).toBeInTheDocument()
    expect(line.getByText('2 minutes are missing: 09:31, 09:32.')).toBeInTheDocument()
    await tell({ ...LIVE, last_price: { ts: at('09:45:08'), from: 'file' }, reason: 'line_lost' })
    expect(line.getByText(/from the recorder's file: the connection to the exchange broke off\.$/)).toBeInTheDocument()
    expect(line.queryByText(/missing/)).not.toBeInTheDocument()
    await tell(STOPPED)
    expect(line.getByText('Live data has stopped: the connection to the exchange broke off.')).toBeInTheDocument()
    expect(names()).toHaveLength(3)
  })

  it('says that prices come from the file while the own line is not set up, and to an admin which settings that waits for', async () => {
    const { tell } = await startLive(FROM_THE_FILE)
    const line = within(dataLine())
    expect(line.getByText("Prices come from the recorder's file.")).toBeInTheDocument()
    expect(line.getByText('Last price at 09:45:08, 2 seconds old.')).toBeInTheDocument()
    expect(line.getByText('2 settings are missing.')).toBeInTheDocument()
    await userEvent.click(line.getByRole('button', { name: 'Which?' }))
    expect(line.getAllByRole('listitem')).toHaveLength(2)
    await tell(LIVE)
    expect(line.queryByText(/setting|recorder/)).not.toBeInTheDocument()
    expect(line.queryByRole('list')).not.toBeInTheDocument()
  })

  it('shows everybody what is worth knowing, behind a press, and an admin the settings below it', async () => {
    const warnings = [{ name: 'no_holidays', of: '2021' }]
    const { tell } = await startLive({ ...FROM_THE_FILE, warnings }, { 'GET /api/v1/auth/me': signedIn('user') })
    const line = within(dataLine())
    expect(line.getByText('1 note.')).toBeInTheDocument()
    expect(line.queryByText(/setting/)).not.toBeInTheDocument()
    await userEvent.click(line.getByRole('button', { name: 'Which?' }))
    expect(line.getAllByRole('listitem').map((each) => each.textContent)).toEqual(['No holidays of 2021 are entered, so the days left to an expiry in that year are not sure.'])
    await tell(LIVE)
    expect(line.queryByRole('button', { name: 'Which?' })).not.toBeInTheDocument()
  })

  it('that the server has lost begins again by itself, keeps the picture until then, and says what is gone', async () => {
    let id = 'r1'
    const opens: Route = (body) => liveOpened({ ...THE_SETTING, seed: 88 }, false, id)(body)
    const visited = await startLive(LIVE, { opens, 'GET /api/v1/replays/r2': () => Response.json(stateAt(0)) })
    await lostForGood(visited)
    const { sent, tell } = visited
    id = 'r2'
    await tell({ ...LIVE, now_ts: at('09:46') })
    await waitFor(() => expect(calls(sent)).toHaveLength(2))
    expect(calls(sent)).toEqual([
      ['POST', '/api/v1/replays', OPEN_LIVE],
      ['POST', '/api/v1/replays', OPEN_LIVE],
    ])
    expect(await screen.findByText(AGAIN)).toBeInTheDocument()
    expect(screen.getAllByRole('region', { name: /^Chart 1 of/ })).toHaveLength(1)
  })

  it('says nothing of a new start when only the connection broke', async () => {
    const visited = await startLive(LIVE, { opens: liveOpened({ ...THE_SETTING, seed: 88 }) })
    await lostForGood(visited)
    const { sent, tell } = visited
    await tell({ ...LIVE, now_ts: at('09:46') })
    await waitFor(() => expect(calls(sent)).toHaveLength(2))
    await settle()
    expect(calls(sent).every(([method]) => method === 'POST')).toBe(true)
    expect(screen.queryByText(AGAIN)).not.toBeInTheDocument()
  })

  it('has no clock to move and no order to place', async () => {
    const { sent } = await startLive(LIVE)
    expect(screen.queryByRole('region', { name: 'The clock' })).not.toBeInTheDocument()
    await userEvent.keyboard(' {ArrowRight}{ArrowLeft}')
    await settle()
    expect(calls(sent).filter(([, path]) => String(path).endsWith('/control'))).toEqual([])
    for (const each of screen.getAllByRole('button')) {
      expect(each).not.toHaveAccessibleName(/order|buy|sell/i)
    }
  })

  it('asks for a picture once for each new one of the server, and never between', async () => {
    const { pictures, say, tell } = await startLive(LIVE)
    pictures.reply = (keys) => Response.json(pictureOf(keys, pictures.asked.length))
    await say(stateAt(0))
    expect(pictures.asked).toHaveLength(1)
    const later = (seconds: number) => ({ ts: at('09:45') + seconds * 1000 })
    await say(stateAt(0, {}, later(5)))
    await tell({ ...LIVE, now_ts: at('09:45:30') })
    await say(stateAt(0, {}, later(59)))
    expect(pictures.asked).toHaveLength(1)
    await say(stateAt(1, { version: 2 }))
    expect(pictures.asked).toHaveLength(2)
  })

  it('keeps the what-if that still runs after a reload, and asks for no other', async () => {
    const { sent } = await startLive(LIVE, { opens: liveOpened({ ...THE_SETTING, seed: 88 }) })
    expect(calls(sent)).toEqual([['POST', '/api/v1/replays', OPEN_LIVE]])
  })

  it('opens by itself when the first whole minute has ended', async () => {
    const { sent, tell } = visitLive({ ...LIVE, underlyings: [underlying('NIFTY', { minutes: 0 })] })
    expect(await screen.findByText('The first picture comes when the first whole minute has ended.')).toBeInTheDocument()
    expect(calls(sent)).toEqual([])
    await tell(LIVE)
    await screen.findAllByRole('region', { name: /^Chart 1 of/ })
    expect(calls(sent)).toHaveLength(2)
  })

  it('offers only the indices that live data is kept for, and says why one has no picture', async () => {
    const two = [underlying('NIFTY'), underlying('SENSEX', { expiry: '2021-02-05' }), underlying('BANKNIFTY', { refused: 'other_expiry' })]
    const { sent, router } = await startLive({ ...LIVE, underlyings: two }, { 'GET /api/v1/what-if/offer?underlying=SENSEX': () => Response.json({ ...THE_OFFER, underlying: 'SENSEX' }) })
    const select = screen.getByRole('combobox', { name: 'Underlying' })
    const options = within(select).getAllByRole('option') as HTMLOptionElement[]
    expect(options.map((each) => [each.textContent, each.disabled])).toEqual([
      ['NIFTY', false],
      ['SENSEX', false],
      ['BANKNIFTY: its options expire in a way the tool does not price', true],
    ])
    await userEvent.selectOptions(select, 'SENSEX')
    await waitFor(() => expect(router.state.location.search).toEqual({ data: 'live', underlying: 'SENSEX' }))
    await waitFor(() => expect(calls(sent)).toContainEqual(['POST', '/api/v1/replays', { ...OPEN_LIVE, underlying: 'SENSEX' }]))
  })

  it('waits for a press before it closes a replay with a strategy, and names it', async () => {
    replayStore.hold(
      { id: 'mine', grid: { first_ts: 0, last_ts: 1, seconds: 1, gaps: [] }, chain: null, date: '2021-01-29', underlying: 'NIFTY', attached: 'straddle v3', plan: null },
      null,
    )
    const { sent } = visitLive(LIVE, {
      'GET /api/v1/replays/mine': () => Response.json(stateAt(0)),
      'DELETE /api/v1/replays/mine': () => new Response(null, { status: 204 }),
    })
    expect(await screen.findByText('Your replay of 2021-01-29, NIFTY, with straddle v3 is open. Starting here closes it.')).toBeInTheDocument()
    await settle()
    expect(calls(sent)).toEqual([])
    await userEvent.click(screen.getByRole('button', { name: 'Close it and go live' }))
    await screen.findAllByRole('region', { name: /^Chart 1 of/ })
    expect(calls(sent)[0]).toEqual(['DELETE', '/api/v1/replays/mine', undefined])
  })

  it('keeps its last picture while the line is opened again, and goes on by itself', async () => {
    const { sent, tell } = await startLive(LIVE)
    await tell({ ...LIVE, state: 'waiting', waiting_for: 'line', reason: 'line_lost' })
    expect(names()).toHaveLength(3)
    expect(within(dataLine()).getByText('Last price at 09:45:08, 2 seconds old, from the line.')).toBeInTheDocument()
    await tell({ ...LIVE, now_ts: at('09:46') })
    expect(names()).toHaveLength(3)
    expect(calls(sent)).toHaveLength(2)
  })

  it('waits without a warning until the first minute that the server can draw, and then opens by itself', async () => {
    const early = (clock: string, minutes: number): LiveStatus => ({ ...LIVE, now_ts: at(clock), underlyings: LIVE.underlyings.map((each) => ({ ...each, minutes })) })
    const { sent, tell } = visitLive({ ...WAITING, now_ts: at('09:15:20') }, { 'GET /api/v1/what-if/offer?underlying=NIFTY': () => Response.json({ ...THE_OFFER, starts: { ...THE_OFFER.starts, first: '09:20' } }) })
    expect(await screen.findByText('The first picture comes at 09:20.')).toBeInTheDocument()
    await tell(early('09:17:05', 2))
    expect(screen.getByText('The first picture comes at 09:20.')).toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Try again' })).not.toBeInTheDocument()
    expect(calls(sent)).toHaveLength(0)
    await tell(early('09:20:05', 5))
    await screen.findAllByRole('region', { name: /^Chart 1 of/ })
    expect(calls(sent)).toHaveLength(2)
  })

  it('that cannot be opened says why and tries again on a press, not at every look', async () => {
    let isOpen = false
    const refuses = () => Response.json({ error: { code: 'live_not_open', message: 'live data waits for the line', details: [] } }, { status: 409 })
    const { sent, tell } = visitLive(LIVE, { opens: (body) => (isOpen ? liveOpened()(body) : refuses()) })
    expect(await screen.findByText(/live data waits for the line/)).toBeInTheDocument()
    await tell({ ...LIVE, now_ts: at('09:46') })
    expect(calls(sent)).toHaveLength(1)
    isOpen = true
    await userEvent.click(screen.getByRole('button', { name: 'Try again' }))
    await screen.findAllByRole('region', { name: /^Chart 1 of/ })
  })

  it('that no picture can be drawn for yet is tried again with every whole minute, without a press', async () => {
    let isRefused = true
    const refuses = () => Response.json({ error: { code: 'what_if_refused', message: 'only 52', details: [{ code: 'few_past_days', words: 'only 52' }] } }, { status: 422 })
    const { sent, tell } = visitLive(LIVE, { 'PUT /api/v1/replays/r1/what-if': () => (isRefused ? refuses() : Response.json(THE_SETTING)) })
    expect(await screen.findByText('Nothing is drawn for NIFTY yet: too few past days are like it to draw from.')).toBeInTheDocument()
    expect(screen.getByText('It is tried again with every whole minute.')).toBeInTheDocument()
    const puts = () => calls(sent).filter((each) => /PUT/.test(JSON.stringify(each))).length
    expect(puts()).toBe(1)
    await tell({ ...LIVE, now_ts: at('09:46') })
    expect(puts()).toBe(1)
    isRefused = false
    await tell({ ...LIVE, underlyings: LIVE.underlyings.map((each) => ({ ...each, minutes: each.minutes + 1 })) })
    await screen.findAllByRole('region', { name: /^Chart 1 of/ })
    expect(puts()).toBe(2)
  })

  it('is no replay of the replay page', async () => {
    const { router } = await startLive(LIVE)
    await router.navigate({ to: '/replay', search: {} })
    await settle()
    expect(screen.queryByRole('timer', { name: 'Replay clock' })).not.toBeInTheDocument()
    await router.navigate({ to: '/what-if', search: {} })
    expect(await screen.findAllByRole('region', { name: /^Chart 1 of/ })).toHaveLength(1)
    expect(isChosen('Live data')).toBe(true)
  })
})

describe('a link', () => {
  it('to live data on a day without a session leads to the question, with the reason', async () => {
    const { sent } = visitLive(NO_SESSION, { path: LIVE_LINK })
    expect(await screen.findByText('The exchange is shut today, so there is no live data.')).toBeInTheDocument()
    expect(await screen.findByRole('combobox', { name: 'Day' })).toBeInTheDocument()
    expect(isChosen('Historical data')).toBe(true)
    expect(calls(sent)).toEqual([])
  })
})
