import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import type { ChainAnswer } from '../../../src/api/types/whatif'
import { pointer } from '../../../src/whatif/pointer'
import { json } from '../../pages/admin/serve'
import { PICTURE, SETTING } from '../answers'
import { CLOSE, MINUTE, PROVEN, THREE } from '../timeAnswers'
import { chainAt, chainPath, openChain, priced } from './chainPage'

const NORMAL = { [`GET ${chainPath('normal', THREE)}`]: chainAt('normal', THREE) }
const NOT_TESTED = 'Not tested yet: these paths have not been held against past days.'

function heads() {
  return screen.getAllByRole('columnheader').map((each) => each.textContent)
}

function row(name: string) {
  return within(screen.getByRole('row', { name: new RegExp(`${name}(?! [CP]E)`) }))
}

function strikesOf(count: number, atm: number): ChainAnswer['strikes'] {
  return Array.from({ length: count }, (_, at) => ({ strike_paise: atm + (at - (count - 1) / 2) * 5000, ce: priced(100 + at), pe: priced(900 - at) }))
}

describe('the tab Chain', () => {
  it("asks once for the normal line at the picture's minute, without the spread", async () => {
    const { sent } = openChain(NORMAL)
    expect(await screen.findByRole('table', { name: 'Option chain on the normal line' })).toBeVisible()
    expect(sent.map(({ path }) => path)).toEqual([chainPath('normal', THREE)])
    expect(screen.getByText('Without the spread: whoever buys pays more, whoever sells gets less.')).toBeVisible()
  })

  it('asks for nothing before there is a picture', () => {
    const { sent } = openChain({}, { picture: null })
    expect(screen.getByText('The chain is read with the first picture.')).toBeVisible()
    expect(sent).toEqual([])
  })

  it("asks for nothing while it is out of the column's view, and keeps what it shows", async () => {
    const { sent, seen } = openChain({ ...NORMAL, [`GET ${chainPath('normal', THREE + 4 * MINUTE)}`]: chainAt('normal', THREE + 4 * MINUTE) }, {}, false)
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)))
    expect(sent).toEqual([])
    seen.show(() => true)
    await screen.findByRole('table')
    seen.show(() => false)
    act(() => pointer.put(THREE + 4 * MINUTE))
    await act(() => new Promise((resolve) => setTimeout(resolve, 400)))
    expect(sent).toHaveLength(1)
    expect(screen.getByRole('table')).toBeVisible()
  })

  it('shows the call, the strike and the put at 20 rem, each price with its price at the start below', async () => {
    const { wide } = openChain(NORMAL)
    await screen.findByRole('table')
    wide(18.5)
    expect(heads()).toEqual(['Call', 'Strike', 'Put'])
    expect(row('19,950').getAllByRole('cell').map((each) => each.textContent)).toEqual(['100.3097.55', '39.0543.00'])
    expect(screen.getByText(/In small type below each price: the price at the start/)).toBeVisible()
  })

  it('gives the start and the IV columns of their own where its own width has room for them', async () => {
    const { wide } = openChain(NORMAL)
    await screen.findByRole('table')
    wide(34)
    expect(heads()).toEqual(['Call', 'Strike', 'Put', 'IV', 'At the start', 'Price', 'Price', 'At the start', 'IV'])
    expect(row('19,950').getAllByRole('cell').map((each) => each.textContent)).toEqual(['12.8%', '97.55', '100.30', '39.05', '43.00', '12.8%'])
    wide(18.5)
    expect(heads()).toEqual(['Call', 'Strike', 'Put'])
  })

  it('adds the chart of a price that is pressed, and marks the prices that have one', async () => {
    const onChart = vi.fn()
    openChain(NORMAL, { onChart, shown: ['spot', 'pe:1995000'] })
    await userEvent.click(await screen.findByRole('button', { name: 'Chart of 20,000 CE, ₹71.00' }))
    expect(onChart.mock.calls).toEqual([['ce:2000000']])
    expect(screen.getByRole('button', { name: '19,950 PE, ₹39.05, has a chart' })).toBeVisible()
  })

  it('follows the line chosen, and the minute last pointed at', async () => {
    const later = THREE + 5 * MINUTE
    const { sent } = openChain({
      ...NORMAL,
      [`GET ${chainPath('lower', THREE)}`]: chainAt('lower', THREE),
      [`GET ${chainPath('lower', later)}`]: chainAt('lower', later, { spot_paise: 1_996_290 }),
    })
    await screen.findByRole('table')
    await userEvent.click(screen.getByRole('radio', { name: 'Lower' }))
    await screen.findByRole('table', { name: 'Option chain on the lower line' })
    act(() => {
      for (let at = 1; at <= 5; at += 1) {
        pointer.put(THREE + at * MINUTE)
      }
      pointer.put(null)
    })
    expect(await screen.findByText('At 15:05 the index stands at 19,962.9.')).toBeVisible()
    expect(sent.map(({ path }) => path)).toEqual([chainPath('normal', THREE), chainPath('lower', THREE), chainPath('lower', later)])
  })

  it('offers the added line only where there is one, and comes back to the normal one without it', async () => {
    const { show } = openChain({ ...NORMAL, [`GET ${chainPath('added', THREE)}`]: chainAt('added', THREE) })
    await userEvent.click(screen.getByRole('radio', { name: 'Added' }))
    await screen.findByRole('table', { name: 'Option chain on the added line' })
    show({ setting: { ...SETTING, line: null } })
    expect(screen.queryByRole('radio', { name: 'Added' })).not.toBeInTheDocument()
    expect(await screen.findByRole('table', { name: 'Option chain on the normal line' })).toBeVisible()
  })

  it.each([
    ['later than the picture', THREE + 5 * MINUTE, THREE + 2 * MINUTE],
    ['between the start and the picture', THREE + MINUTE, THREE + MINUTE],
    ['before the start', THREE - MINUTE, THREE + 2 * MINUTE],
  ])('reads the real day up to now alone: %s', async (_, pointed, read) => {
    const now = THREE + 2 * MINUTE
    const { sent } = openChain(
      { [`GET ${chainPath('normal', now, 3)}`]: chainAt('normal', now, { version: 3 }), [`GET ${chainPath('real', read, 3)}`]: chainAt('real', read, { version: 3 }) },
      { picture: { ...PICTURE, version: 3, minute_ts: now }, position: now },
    )
    await screen.findByRole('table')
    act(() => pointer.put(pointed))
    await userEvent.click(screen.getByRole('radio', { name: 'Real' }))
    await screen.findByRole('table', { name: 'Option chain on the real day' })
    await act(() => new Promise((resolve) => setTimeout(resolve, 400)))
    expect(sent.at(-1)?.path).toBe(chainPath('real', read, 3))
    expect(screen.getByText(/The real day is read up to 15:02, where the picture stands./)).toBeVisible()
  })

  it.each([
    ['after the close', CLOSE + MINUTE],
    ['before the picture', THREE - MINUTE],
  ])('asks for no minute %s on a drawn line', async (_, minute) => {
    const { sent } = openChain(NORMAL)
    await screen.findByRole('table')
    act(() => pointer.put(minute))
    await act(() => new Promise((resolve) => setTimeout(resolve, 400)))
    expect(sent).toHaveLength(1)
  })

  it('says of an unknown price that it is unknown and why, never 0', async () => {
    const strikes = [
      { strike_paise: 2_000_000, ce: priced(null, { iv: null, missing: { price: 'no_smile', iv: 'no_smile' } }), pe: priced(5975) },
      { strike_paise: 2_005_000, ce: priced(4775, { at_the_start_paise: null, missing: { at_the_start: 'no_index' } }), pe: priced(null, { missing: { price_paise: 'no_smile' } }) },
    ]
    openChain({ [`GET ${chainPath('normal', THREE)}`]: chainAt('normal', THREE, { strikes }) })
    await screen.findByRole('table')
    const [call, put] = row('20,000').getAllByRole('cell')
    expect(call).toHaveTextContent(/^unknown50\.00$/)
    expect(within(call).queryByRole('button')).not.toBeInTheDocument()
    expect(put).toHaveTextContent('59.75')
    expect(row('20,050').getAllByRole('cell')[0]).toHaveTextContent(/^47\.75unknown$/)
    expect(screen.getByText('20,000 CE and 20,050 PE unknown: no option around the index traded at this minute.')).toBeVisible()
    expect(screen.getByText('20,050 CE unknown at the start: the index has no price at this minute.')).toBeVisible()
    expect(screen.queryByText('0.00')).not.toBeInTheDocument()
  })

  it('marks a price beyond the traded strikes and says what the mark means, only where there is one', async () => {
    const strikes = [{ strike_paise: 2_000_000, ce: priced(7100, { beyond_traded_strikes: true }), pe: priced(5975) }]
    openChain({ [`GET ${chainPath('normal', THREE)}`]: chainAt('normal', THREE, { strikes }), [`GET ${chainPath('upper', THREE)}`]: chainAt('upper', THREE) })
    await screen.findByRole('table')
    const [call, put] = row('20,000').getAllByRole('cell')
    expect(call).toHaveTextContent('71.00†')
    expect(put).not.toHaveTextContent('†')
    expect(screen.getByText('† Beyond the last strike that traded at the start.')).toBeVisible()
    await userEvent.click(screen.getByRole('radio', { name: 'Upper' }))
    await screen.findByRole('table', { name: 'Option chain on the upper line' })
    expect(screen.queryByText(/Beyond the last strike/)).not.toBeInTheDocument()
  })

  it('marks the strike at the money there, and shows ten strikes on either side until all are asked for', async () => {
    openChain({ [`GET ${chainPath('normal', THREE)}`]: chainAt('normal', THREE, { strikes: strikesOf(41, 2_000_000) }) })
    await screen.findByRole('table')
    const body = () => screen.getAllByRole('rowheader').map((each) => each.textContent)
    expect(body()).toHaveLength(21)
    expect(body()[10]).toBe('20,000ATM')
    expect(body().filter((each) => each?.includes('ATM'))).toHaveLength(1)
    await userEvent.click(screen.getByRole('button', { name: 'Show all 41 strikes' }))
    expect(body()).toHaveLength(41)
    await userEvent.click(screen.getByRole('button', { name: 'Show the 21 around the money' }))
    expect(body()).toHaveLength(21)
  })

  it('says "Not tested yet" on every drawn line until the paths and the prices have passed, never on the real day', async () => {
    const { show } = openChain({ ...NORMAL, [`GET ${chainPath('real', THREE)}`]: chainAt('real', THREE) })
    await screen.findByRole('table')
    expect(screen.getByText(NOT_TESTED)).toBeVisible()
    show({ offer: { ...PROVEN, marks: { ...PROVEN.marks, prices: null } } })
    expect(screen.getByText("Not tested yet: the rule's prices have not been held against real ones.")).toBeVisible()
    show({ offer: { ...PROVEN, marks: { ...PROVEN.marks, prices: false } } })
    expect(screen.getByText("The rule's prices have not passed their test.")).toBeVisible()
    show({ offer: PROVEN })
    expect(screen.queryByText(NOT_TESTED)).not.toBeInTheDocument()
    show({})
    await userEvent.click(screen.getByRole('radio', { name: 'Real' }))
    await screen.findByRole('table', { name: 'Option chain on the real day' })
    expect(screen.queryByText(NOT_TESTED)).not.toBeInTheDocument()
  })

  it('says when the index or the whole chain is not there', async () => {
    openChain({ [`GET ${chainPath('normal', THREE)}`]: chainAt('normal', THREE, { spot_paise: null, at_the_money_paise: null, strikes: [] }) })
    expect(await screen.findByText('At 15:00 the index is unknown.')).toBeVisible()
    expect(screen.getByText('No option had traded before the start, so there is no chain.')).toBeVisible()
    expect(screen.queryByRole('table')).not.toBeInTheDocument()
  })

  it('says why a line has no chain at that minute, as the server names it', async () => {
    const empty = { spot_paise: null, at_the_money_paise: null, strikes: [], missing: { strikes: 'not_reached_yet' as const } }
    openChain({ [`GET ${chainPath('normal', THREE)}`]: chainAt('normal', THREE, empty) })
    expect(await screen.findByText('There is no chain at this minute: the replay has not gone further yet.')).toBeInTheDocument()
    expect(screen.queryByText(/No option had traded/)).not.toBeInTheDocument()
  })

  it('says what could not be read, and shows no other line in its place', async () => {
    const failed = json({ error: { code: 'internal', message: 'the server stumbled', details: [] } }, 500)
    openChain({ ...NORMAL, [`GET ${chainPath('upper', THREE)}`]: failed })
    await screen.findByRole('table')
    await userEvent.click(screen.getByRole('radio', { name: 'Upper' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('The chain could not be read: the server stumbled')
    expect(screen.queryByRole('table')).not.toBeInTheDocument()
  })

  it('takes a picture that has moved on for no failure and keeps the chain before it', async () => {
    const moved = json({ error: { code: 'what_if_moved', message: 'the picture has moved on', details: [] } }, 409)
    const { sent, show } = openChain({ ...NORMAL, [`GET ${chainPath('normal', THREE + MINUTE, 2)}`]: moved })
    await screen.findByRole('table')
    show({ picture: { ...PICTURE, version: 2, minute_ts: THREE + MINUTE } })
    await waitFor(() => expect(sent).toHaveLength(2))
    await act(() => new Promise((resolve) => setTimeout(resolve, 20)))
    expect(screen.getByRole('table')).toBeVisible()
    expect(screen.queryByText(/could not be read/)).not.toBeInTheDocument()
  })
})
