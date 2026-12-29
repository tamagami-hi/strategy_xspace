import { cleanup, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { WhatIfAsked } from '../../../src/api/types/whatif'
import { replayStore } from '../../../src/replay/replayStore'
import { NOT_TESTED } from '../../../src/whatif/words'
import { changes, json } from '../admin/serve'
import { LINK, START, THE_OFFER, THE_SETTING, begun, settle, start, startAndDraw, stateAt, visit } from './desk'

const wishes = vi.hoisted(() => ({ next: {} as WhatIfAsked }))

vi.mock('../../../src/whatif/WhatIfChart', () => import('../../whatif/StandInChart'))
vi.mock('../../../src/pages/whatif/parts', () => ({
  PARTS: [
    {
      id: 'lines',
      title: 'Lines',
      Body: ({ onAsk, refused }: { onAsk: (asked: WhatIfAsked) => void; refused: string | null }) => (
        <>
          <button type="button" onClick={() => onAsk(wishes.next)}>
            Ask
          </button>
          <p>Refused: {refused ?? 'nothing'}</p>
        </>
      ),
    },
  ],
}))

const PUT = 'PUT /api/v1/replays/r1/what-if'

beforeEach(() => localStorage.clear())

function refusal(code: string) {
  return json({ error: { code: 'what_if_refused', message: "the engine's own sentence", details: [{ code, words: 'x' }] } }, 422)
}

function field(name: string) {
  return screen.findByRole('combobox', { name })
}

function optionsOf(select: HTMLElement) {
  return within(select).getAllByRole('option') as HTMLOptionElement[]
}

function sentTo(sent: { method: string; path: string; body: unknown }[], end: string) {
  return sent.filter((each) => each.method !== 'GET' && each.path.endsWith(end)).map((each) => each.body)
}

describe('before a start', () => {
  it('stands the question alone, with what the page does, and opens nothing', async () => {
    const { sent, strays } = visit('/what-if')
    await field('Day')
    expect(screen.getByText(/thousands of ways the rest of the day could have gone/)).toBeInTheDocument()
    expect(screen.getByText(NOT_TESTED)).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Start' })).toHaveAttribute('title', 'Choose a day first.')
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    expect(changes(sent)).toEqual([])
    expect(strays).toEqual([])
  })

  it('offers every held day under its year, marks an expiry day, and says why a day cannot be chosen', async () => {
    visit('/what-if')
    const day = await field('Day')
    expect(within(day).getAllByRole('group').map((each) => each.getAttribute('label'))).toEqual(['2021', '2020', '2019'])
    expect(optionsOf(day).map((each) => [each.textContent, each.disabled])).toEqual([
      ['Day', false],
      ['2021-02-02: held by the second alone', true],
      ['2021-02-01', false],
      ['2021-01-29', false],
      ['2021-01-28 ◆ expiry day', false],
      ['2021-01-27: kept unseen until the tool has been tested on it', true],
      ['2020-12-31 ◆ expiry day', false],
      ['2019-05-23: no rule made only from earlier days exists', true],
    ])
  })

  it('takes the day by the minute or by the second, and says which days the chosen data lacks', async () => {
    const { sent, router } = visit('/what-if')
    const day = await field('Day')
    const data = within(screen.getByRole('group', { name: 'The data' }))
    const lacking = () => optionsOf(day).filter((each) => each.disabled).map((each) => each.textContent)
    expect(data.getByRole('button', { name: 'By the minute' })).toHaveAttribute('aria-pressed', 'true')
    expect(lacking()).toContain('2021-02-02: held by the second alone')
    await userEvent.selectOptions(day, '2021-02-01')
    await userEvent.click(data.getByRole('button', { name: 'By the second' }))
    expect(lacking()).toEqual([
      '2021-02-01: held by the minute alone',
      '2021-01-28 ◆ expiry day: held by the minute alone',
      '2021-01-27: kept unseen until the tool has been tested on it',
      '2020-12-31 ◆ expiry day: held by the minute alone',
      '2019-05-23: no rule made only from earlier days exists',
    ])
    expect(screen.getByRole('button', { name: 'Start' })).toHaveAttribute('title', '2021-02-01 cannot be started: held by the minute alone.')
    await userEvent.selectOptions(day, '2021-01-29')
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await waitFor(() => expect(sentTo(sent, '/replays')).toEqual([{ date: '2021-01-29', underlying: 'NIFTY' }]))
    await waitFor(() => expect(router.state.location.search).toMatchObject({ date: '2021-01-29', source: 'seconds', seed: 417 }))
  })

  it('refuses a minute outside the hours of a start, in words', async () => {
    const { sent } = visit('/what-if?underlying=NIFTY&date=2021-02-01&minute=15:30')
    await field('Day')
    const button = screen.getByRole('button', { name: 'Start' })
    expect(button).toHaveAttribute('title', 'A start lies between 09:16 and 15:29.')
    await userEvent.click(button)
    expect(changes(sent)).toEqual([])
  })

  it('has no Start without a rule, and says so', async () => {
    visit('/what-if', {}, { ...THE_OFFER, rule: null })
    expect(await screen.findByText('No rule is installed, so nothing can be drawn.')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Start' })).not.toBeInTheDocument()
    expect(screen.queryByRole('combobox', { name: 'Day' })).not.toBeInTheDocument()
  })

  it('has no Start while the past is not whole, and says that and no other reason', async () => {
    visit('/what-if', {}, { ...THE_OFFER, rule: null, missing: { rule: 'no_past' } })
    expect(await screen.findByText(/^The past's minutes are not all there/)).toBeInTheDocument()
    expect(screen.queryByText(/No rule is installed/)).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Start' })).not.toBeInTheDocument()
  })
})

describe('a start', () => {
  it('opens the day, goes to the minute, draws once and puts the drawn seed into the address', async () => {
    const { sent, router } = visit('/what-if')
    await userEvent.selectOptions(await field('Day'), '2021-02-01')
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await screen.findAllByRole('region', { name: /^Chart 1 of/ })
    expect(changes(sent).map(({ method, path, body }) => [method, path, body])).toEqual([
      ['POST', '/api/v1/replays', { date: '2021-02-01', underlying: 'NIFTY', source: 'candles' }],
      ['POST', '/api/v1/replays/r1/control', { action: 'seek', ts: START }],
      ['PUT', '/api/v1/replays/r1/what-if', {}],
    ])
    expect(router.state.location.search).toEqual({ underlying: 'NIFTY', date: '2021-02-01', minute: '09:45', seed: 417, rule: 1 })
  })

  it('comes by itself from a whole address, with the seed it names, and is not repeated by its own address', async () => {
    const { sent, router } = await startAndDraw({}, `${LINK}&seed=99&rule=1`)
    await settle()
    expect(sentTo(sent, '/what-if')).toEqual([{ seed: 99 }])
    expect(sentTo(sent, '/replays')).toHaveLength(1)
    expect(router.state.location.search).toMatchObject({ seed: 99, rule: 1 })
    expect(screen.queryByText(/This link was made with rule/)).not.toBeInTheDocument()
  })

  it('from a link of an older rule says that the paths are other ones', async () => {
    const newer = { ...THE_OFFER, rule: THE_OFFER.rule && { ...THE_OFFER.rule, version: 2 } }
    await begun(visit(`${LINK}&seed=99&rule=1`, { [PUT]: json({ ...THE_SETTING, seed: 99, rule_version: 2 }) }, newer))
    expect(await screen.findByText('This link was made with rule 1. Rule 2 is installed now, so the paths are other ones.')).toBeInTheDocument()
  })

  it('follows another address at once, and keeps nothing of the one before', async () => {
    const { sent, router } = await startAndDraw()
    await router.navigate({ to: '/what-if', search: { underlying: 'NIFTY', date: '2021-01-28', minute: '10:00', seed: 7, rule: 1 } })
    await waitFor(() => expect(sentTo(sent, '/what-if')).toEqual([{}, { seed: 7 }]))
    await waitFor(() => expect(router.state.location.search).toMatchObject({ date: '2021-01-28', minute: '10:00', seed: 7 }))
    expect(sentTo(sent, '/replays')).toHaveLength(2)
  })

  it('refused by the server says it in the words of the page', async () => {
    visit(LINK, { [PUT]: refusal('no_smile') })
    expect(await screen.findByText('Nothing starts on 2021-02-01 at 09:45: no option around the index traded at that minute.')).toBeInTheDocument()
    expect(screen.queryByText(/the engine's own sentence/)).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Start' })).toBeInTheDocument()
  })

  it('that would close a replay with a strategy waits for the press, and names it', async () => {
    replayStore.hold(
      { id: 'mine', grid: { first_ts: 0, last_ts: 1, seconds: 1, gaps: [] }, chain: null, date: '2021-02-01', underlying: 'NIFTY', attached: 'straddle v3', plan: null },
      null,
    )
    const { sent } = visit(LINK, { 'GET /api/v1/replays/mine': json(stateAt(0)), 'DELETE /api/v1/replays/mine': () => new Response(null, { status: 204 }) })
    expect(await screen.findByText('Your replay of 2021-02-01, NIFTY, with straddle v3 is open. Starting here closes it.')).toBeInTheDocument()
    await field('Day')
    await settle()
    expect(changes(sent)).toEqual([])
    await userEvent.click(screen.getByRole('button', { name: 'Start' }))
    await screen.findAllByRole('region', { name: /^Chart 1 of/ })
    expect(changes(sent).map(({ method, path }) => `${method} ${path}`).slice(0, 2)).toEqual(['DELETE /api/v1/replays/mine', 'POST /api/v1/replays'])
  })

  it('is offered again on the next visit, with the same seed', async () => {
    await start({}, `${LINK}&seed=99&rule=1`)
    cleanup()
    replayStore.drop()
    const { sent } = visit('/what-if')
    await userEvent.click(await screen.findByRole('button', { name: 'The last start again: NIFTY, 2021-02-01, from 09:45' }))
    await waitFor(() => expect(sentTo(sent, '/what-if')).toEqual([{ seed: 99 }]))
  })
})

describe('a wish of a tab', () => {
  async function ask(asked: WhatIfAsked) {
    wishes.next = asked
    await userEvent.click(screen.getByRole('tab', { name: 'Lines' }))
    await userEvent.click(screen.getByRole('button', { name: 'Ask' }))
    await settle()
  }

  it('draws again with its seed, which goes into the address and opens nothing anew', async () => {
    const { sent, router } = await startAndDraw()
    await ask({ seed: 5, line: null })
    expect(sentTo(sent, '/what-if')).toEqual([{}, { seed: 5, line: null }])
    await waitFor(() => expect(router.state.location.search).toMatchObject({ seed: 5 }))
    await settle()
    expect(sentTo(sent, '/replays')).toHaveLength(1)
    expect(sentTo(sent, '/what-if')).toHaveLength(2)
  })

  it('that cannot be bent is left to the tab, and any other refusal is said by the page', async () => {
    let answer = json(THE_SETTING)
    await startAndDraw({ [PUT]: (body) => answer(body) })
    answer = refusal('line_out_of_reach')
    await ask({ seed: 417, line: { kind: 'move', percent: 9 } })
    expect(screen.getByText('Refused: line_out_of_reach')).toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    answer = refusal('too_late')
    await ask({ seed: 417, line: null })
    expect(screen.getByRole('alert')).toHaveTextContent('Nothing new is drawn on 2021-02-01 at 09:45: too little of the day is left.')
    answer = json(THE_SETTING)
    await ask({ seed: 417, line: null })
    expect(screen.getByText('Refused: nothing')).toBeInTheDocument()
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
  })
})
