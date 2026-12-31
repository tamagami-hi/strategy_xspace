import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { render } from '@testing-library/react'
import { beforeEach, describe, expect, it } from 'vitest'
import type { ReadingAnswer } from '../../src/api/types/whatif'
import { writeKept } from '../../src/pages/shell/kept'
import { TimePart } from '../../src/whatif/TimePart'
import type { NamedLevel } from '../../src/whatif/charts/levels'
import { useChartLevels } from '../../src/whatif/levels'
import type { WhatIfPartProps } from '../../src/whatif/part'
import { pointer } from '../../src/whatif/pointer'
import { type Later, type Route, json, serve } from '../pages/admin/serve'
import { PEAK, PICTURE } from './answers'
import { CLOSE, MINUTE, THREE, TIME, TRUSTED, partProps, readingPath } from './timeAnswers'

const PUT = 'pe:2000000'
const CALL = 'ce:2000000'
const STRADDLE = 'atm_straddle'
const LATER = THREE + MINUTE

function answer(contract: string, changed: Partial<ReadingAnswer> = {}): Route {
  return json({ ...TRUSTED, contract, ts: THREE, ...changed })
}

function namedAt({ words, paise }: NamedLevel) {
  return typeof paise === 'number' ? `${words} at ${paise}` : `${words} at ${paise[0]} on`
}

function Chart({ of }: { of: string }) {
  return <output aria-label={`Lines of ${of}`}>{useChartLevels(of).map(namedAt).join(', ')}</output>
}

function open(routes: Record<string, Route | Later>, first: Partial<WhatIfPartProps> = {}) {
  const sent = serve(routes)
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const page = (props: Partial<WhatIfPartProps> | null) => (
    <QueryClientProvider client={client}>
      {props && <TimePart {...partProps(props)} />}
      <Chart of={PUT} />
      <Chart of={STRADDLE} />
      <Chart of="spot" />
    </QueryClientProvider>
  )
  const view = render(page(first))
  return { sent, show: (props: Partial<WhatIfPartProps> | null) => view.rerender(page(props)) }
}

function paths(sent: readonly { path: string }[]) {
  return sent.map(({ path }) => path)
}

describe('the tab Time', () => {
  it("asks once for the at-the-money straddle at the picture's minute", async () => {
    const { sent } = open({ [`GET ${readingPath(STRADDLE, THREE)}`]: answer(STRADDLE) })
    expect(await screen.findByRole('region', { name: 'What time alone takes' })).toBeVisible()
    expect(screen.getByRole('region', { name: 'The Greeks' })).toBeVisible()
    expect(paths(sent)).toEqual([readingPath(STRADDLE, THREE)])
  })

  it('offers every listed strike as a straddle, a call or a put, and the money first', async () => {
    const [low, call] = ['straddle:1990000', 'ce:1990000']
    const { sent } = open({
      [`GET ${readingPath(STRADDLE, THREE)}`]: answer(STRADDLE),
      [`GET ${readingPath(low, THREE)}`]: answer(low, { strike_paise: 1_990_000 }),
      [`GET ${readingPath(call, THREE)}`]: answer(call),
      [`GET ${readingPath(CALL, THREE)}`]: answer(CALL),
    })
    const [strike, option] = ['Strike', 'Option'].map((name) => within(screen.getByRole('group', { name: 'For' })).getByRole('combobox', { name }))
    const names = (choice: HTMLElement) => [...choice.querySelectorAll('option')].map((each) => each.textContent)
    expect(names(strike)).toEqual(['At the money', '19,900', '19,950', '20,000', '20,050', '20,100'])
    expect(names(option)).toEqual(['straddle', 'call', 'put'])
    expect(await screen.findByText('held at 25,000')).toBeVisible()
    await userEvent.selectOptions(strike, '19,900')
    expect(screen.queryByText(/^held at/)).toBeNull()
    await waitFor(() => expect(paths(sent)).toHaveLength(2))
    await userEvent.selectOptions(option, 'call')
    await waitFor(() => expect(paths(sent)).toHaveLength(3))
    await userEvent.selectOptions(strike, 'At the money')
    expect(await screen.findByText('held at 20,000')).toBeVisible()
    await waitFor(() => expect(paths(sent)).toEqual([STRADDLE, low, call, CALL].map((contract) => readingPath(contract, THREE))))
  })

  it('goes back to the money where the strike kept from another day is not listed', async () => {
    writeKept('whatif:option', { side: 'pe', strike: 1_500_000 })
    const { sent } = open({ [`GET ${readingPath(PUT, THREE)}`]: answer(PUT) })
    expect(await screen.findByText('held at 20,000')).toBeVisible()
    expect(paths(sent)).toEqual([readingPath(PUT, THREE)])
  })

  it('names the strike the reading was priced for, never the one the setting stood at', async () => {
    open({ [`GET ${readingPath(STRADDLE, THREE)}`]: answer(STRADDLE, { strike_paise: 2_010_000 }) })
    expect(screen.queryByText(/^held at/)).toBeNull()
    expect(await screen.findByText('held at 20,100')).toBeVisible()
    expect(screen.queryByText('held at 20,000')).toBeNull()
  })

  it('reads the contract chosen, and one request for a minute pointed at', async () => {
    const { sent } = open({
      [`GET ${readingPath(STRADDLE, THREE)}`]: answer(STRADDLE),
      [`GET ${readingPath(PUT, THREE)}`]: answer(PUT),
      [`GET ${readingPath(PUT, THREE + 5 * MINUTE)}`]: answer(PUT, { ts: THREE + 5 * MINUTE }),
    })
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Option' }), 'put')
    await screen.findByText(/Point at a minute/)
    act(() => {
      for (let at = 1; at <= 5; at += 1) {
        pointer.put(THREE + at * MINUTE)
      }
      pointer.put(null)
    })
    expect(await screen.findByText(/The lines are read at 15:05/)).toBeVisible()
    expect(paths(sent)).toEqual([readingPath(STRADDLE, THREE), readingPath(PUT, THREE), readingPath(PUT, THREE + 5 * MINUTE)])
  })

  it.each([
    ['before the picture', THREE - MINUTE],
    ['after the close', CLOSE + MINUTE],
  ])('asks for no minute %s', async (_, minute) => {
    const { sent } = open({ [`GET ${readingPath(STRADDLE, THREE)}`]: answer(STRADDLE) })
    await screen.findByText(/Point at a minute/)
    act(() => pointer.put(minute))
    await act(() => new Promise((resolve) => setTimeout(resolve, 400)))
    expect(paths(sent)).toHaveLength(1)
    expect(screen.getByText(/Point at a minute/)).toBeVisible()
  })

  it('asks nothing before there is a picture', () => {
    const { sent } = open({}, { picture: null })
    expect(screen.getByText('What time takes is read with the first picture.')).toBeVisible()
    expect(sent).toEqual([])
  })

  it('draws "if nothing moves" into the chart of the contract, while the tab is open', async () => {
    const { show } = open({ [`GET ${readingPath(STRADDLE, THREE)}`]: answer(STRADDLE) })
    await waitFor(() => expect(screen.getByLabelText('Lines of atm_straddle')).toHaveTextContent('If nothing moves'))
    expect(screen.getByLabelText(`Lines of ${PUT}`)).toBeEmptyDOMElement()
    show(null)
    expect(screen.getByLabelText('Lines of atm_straddle')).toBeEmptyDOMElement()
  })

  it('draws no line whose part of the day is not trusted', async () => {
    open({ [`GET ${readingPath(STRADDLE, THREE)}`]: answer(STRADDLE, { time: { ...TIME, trusted: null } }) })
    await screen.findByText(/is not shown yet/)
    expect(screen.getByLabelText('Lines of atm_straddle')).toBeEmptyDOMElement()
  })

  it('keeps the reading of the last picture until the new one is read, and lends it no line', async () => {
    const second = { ...PICTURE, version: 2, minute_ts: LATER }
    let let_go: (response: Response) => void = () => undefined
    const { show } = open({
      [`GET ${readingPath(STRADDLE, THREE)}`]: answer(STRADDLE),
      [`GET ${readingPath(STRADDLE, LATER, 2)}`]: () => new Promise<Response>((resolve) => (let_go = resolve)),
    })
    await screen.findByText(/^₹64\.60 is/)
    show({ picture: second })
    expect(screen.getByText(/^₹64\.60 is/)).toBeVisible()
    expect(screen.getByLabelText('Lines of atm_straddle')).toBeEmptyDOMElement()
    const next = { ...TRUSTED, version: 2, contract: STRADDLE, ts: LATER, time: { ...TIME, ts: LATER, price_paise: 6455, time_value_paise: 5255 } }
    await act(async () => let_go(Response.json(next)))
    expect(await screen.findByText(/^₹64\.55 is/)).toBeVisible()
    expect(screen.getByLabelText('Lines of atm_straddle')).toHaveTextContent('If nothing moves')
  })

  it('takes a picture that has moved on for no failure', async () => {
    const moved = json({ error: { code: 'what_if_moved', message: 'the picture has moved on', details: [] } }, 409)
    const { sent, show } = open({ [`GET ${readingPath(STRADDLE, THREE)}`]: answer(STRADDLE), [`GET ${readingPath(STRADDLE, LATER, 2)}`]: moved })
    await screen.findByText(/^₹64\.60 is/)
    show({ picture: { ...PICTURE, version: 2, minute_ts: LATER } })
    await waitFor(() => expect(sent).toHaveLength(2))
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)))
    expect(screen.getByText(/^₹64\.60 is/)).toBeVisible()
    expect(screen.queryByText(/could not be read/)).not.toBeInTheDocument()
  })

  it('says what could not be read, and shows no other contract in its place', async () => {
    const failed = json({ error: { code: 'internal', message: 'the server stumbled', details: [] } }, 500)
    open({ [`GET ${readingPath(STRADDLE, THREE)}`]: answer(STRADDLE), [`GET ${readingPath(PUT, THREE)}`]: failed })
    await screen.findByText(/^₹64\.60 is/)
    await userEvent.selectOptions(screen.getByRole('combobox', { name: 'Option' }), 'put')
    expect(await screen.findByRole('alert')).toHaveTextContent('What time takes could not be read: the server stumbled')
    expect(screen.queryByText(/^₹64\.60 is/)).not.toBeInTheDocument()
  })

  describe('after a fast move', () => {
    const FELL = { ...PEAK, highest: { ...PEAK.highest, paise: 9320, ts: THREE - 24 * MINUTE }, level_to_see_it_again_paise: 1_995_340 }
    const NAMES = [`Lines of ${PUT}`, 'Lines of spot']
    const lines = () => NAMES.map((name) => screen.getByLabelText(name).textContent)

    beforeEach(() => writeKept('whatif:option', { side: 'pe', strike: 2_000_000 }))

    it("draws the peak into the contract's chart and the level it takes into the spot's", async () => {
      open({ [`GET ${readingPath(PUT, THREE)}`]: answer(PUT, { peak: FELL, missing: {} }) })
      const greeks = await screen.findByRole('region', { name: 'The Greeks' })
      expect(greeks.nextElementSibling).toBe(screen.getByRole('region', { name: 'The peak' }))
      expect(lines()).toEqual(['If nothing moves at 6460 on, Peak 14:36 at 9320', 'Peak again at 1995340'])
    })

    it('draws the peak where it was and moves the level with the minute', async () => {
      const later = { ...FELL, level_to_see_it_again_paise: 1_995_200 }
      const { show } = open({
        [`GET ${readingPath(PUT, THREE)}`]: answer(PUT, { peak: FELL, missing: {} }),
        [`GET ${readingPath(PUT, LATER, 2)}`]: answer(PUT, { version: 2, peak: later, missing: {} }),
      })
      await screen.findByRole('region', { name: 'The peak' })
      show({ picture: { ...PICTURE, version: 2, minute_ts: LATER } })
      await waitFor(() => expect(lines()).toEqual(['If nothing moves at 6460 on, Peak 14:36 at 9320', 'Peak again at 1995200']))
    })

    const UNTOLD = { level_to_see_it_again: 'peak_failed', moves_still: 'peak_failed', went: 'peak_failed' } as const
    it.each([
      ['there was none', null, { peak: 'no_fast_move' }],
      ['its check has not passed', { ...FELL, level_to_see_it_again_paise: null, moves_still_paise: null, went: null, missing: UNTOLD }, {}],
    ] as const)('draws neither line where %s', async (_, peak, missing) => {
      open({ [`GET ${readingPath(PUT, THREE)}`]: answer(PUT, { peak, missing }) })
      await screen.findByRole('region', { name: 'The Greeks' })
      expect(lines()).toEqual(['If nothing moves at 6460 on', ''])
    })
  })

  it('says why there is no reading of time or of the Greeks', async () => {
    const without = { time: null, greeks: null, missing: { time: 'no_smile', greeks: 'no_smile', peak: 'no_fast_move' } } as const
    open({ [`GET ${readingPath(STRADDLE, THREE)}`]: answer(STRADDLE, without) })
    expect(await screen.findByText('What time takes is not known: no option around the index traded at this minute.')).toBeVisible()
    expect(screen.getByText('The Greeks are not known: no option around the index traded at this minute.')).toBeVisible()
  })
})
