import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { type ReactNode, useState } from 'react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Instrument } from '../../../src/api/types/replay'
import type { ChartSource } from '../../../src/replay/charts/source'
import { type LegChoice, SourcePicker } from '../../../src/replay/charts/SourcePicker'
import { type Sent, json, renderWithClient, serve } from '../../pages/admin/serve'
import { ATM, CE, CHAIN, FUTURE, HIGHER, HIGHER_CE, PE } from '../fixtures'

const DAY = '2026-10-29'
const SEARCHED = `/api/v1/market/instruments?underlying=NIFTY&date=${DAY}&q=NIFTY%20fut&limit=20`
const BANK_SEARCHED = `/api/v1/market/instruments?underlying=BANKNIFTY&date=${DAY}&q=NIFTY%20fut&limit=20`
const onSource = vi.fn()
let sent: Sent[]

interface Given {
  source?: ChartSource
  legs?: LegChoice[]
  spot?: number | null
  strikes?: number[]
  chained?: boolean
  futures?: Instrument[]
  strategy?: boolean
  books?: number[]
}

function Held({ source: first = { kind: 'spot' }, legs = [], spot = ATM, strikes = CHAIN.strikes, chained = true, futures = [], strategy = false, books = [] }: Given) {
  const [source, setSource] = useState<ChartSource>(first)
  const choose = (next: ChartSource) => {
    onSource(next)
    setSource(next)
  }
  return (
    <SourcePicker
      source={source}
      underlying="NIFTY"
      date={DAY}
      strikes={strikes}
      spot={spot}
      legs={legs}
      chained={chained}
      futures={futures}
      strategy={strategy}
      conditions={strategy ? [{ key: 'exit:0:0', label: 'Exit 1: rsi(spot, 14) < 30' }] : []}
      books={books}
      onSource={choose}
    />
  )
}

function Client({ children }: { children: ReactNode }) {
  const [client] = useState(() => new QueryClient())
  return <QueryClientProvider client={client}>{children}</QueryClientProvider>
}

function picker(given: Given = {}) {
  renderWithClient(<Held {...given} />)
}

function chartOf() {
  return screen.getByLabelText<HTMLSelectElement>('Chart of')
}

function optionsOf(name: string) {
  return within(screen.getByLabelText(name))
    .getAllByRole('option')
    .map((each) => each.textContent)
}

async function choose(value: string) {
  await userEvent.selectOptions(chartOf(), value)
}

describe('SourcePicker', () => {
  beforeEach(() => {
    onSource.mockReset()
    sent = serve({
      [`GET ${SEARCHED}`]: json({ items: [FUTURE], next_cursor: null, total: 1 }),
      [`GET ${BANK_SEARCHED}`]: json({ items: [{ ...FUTURE, key: 'FUT:NFO:BANKNIFTY:2026-11-24', underlying: 'BANKNIFTY' }], next_cursor: null, total: 1 }),
    })
  })

  it("offers the underlying, the straddles, a strike's options and another security, and no leg without a strategy", () => {
    picker()
    expect(optionsOf('Chart of')).toEqual([
      'NIFTY spot',
      'India VIX',
      'no future of the day',
      'ATM straddle',
      'Straddle at a strike',
      'CE at a strike',
      'PE at a strike',
      'ATM IV',
      'CE IV at a strike',
      'PE IV at a strike',
      'Another security',
    ])
    expect(screen.queryByRole('group', { name: "The strategy's legs" })).not.toBeInTheDocument()
    expect(chartOf()).toHaveValue('spot')
    expect(screen.queryByLabelText('Strike')).not.toBeInTheDocument()
  })

  it.each([
    ['ce', 'CE'],
    ['pe', 'PE'],
    ['straddle', 'straddle'],
    ['ce_iv', 'CE IV'],
    ['pe_iv', 'PE IV'],
  ])("asks for the %s at the ATM strike first, then at the one chosen", async (kind) => {
    picker({ spot: 2_503_000 })
    await choose(kind)
    expect(onSource).toHaveBeenLastCalledWith({ kind, strike: HIGHER })
    expect(optionsOf('Strike')).toEqual(['24,900', '24,950', '25,000', '25,050 ATM', '25,100'])
    expect(screen.getByLabelText('Strike')).toHaveValue(String(HIGHER))
    await userEvent.selectOptions(screen.getByLabelText('Strike'), '2490000')
    expect(onSource).toHaveBeenLastCalledWith({ kind, strike: 2_490_000 })
    expect(chartOf()).toHaveValue(kind)
  })

  it('keeps the strike chosen when the side changes', async () => {
    picker({ source: { kind: 'ce', strike: 2_490_000 } })
    await choose('pe')
    expect(onSource).toHaveBeenLastCalledWith({ kind: 'pe', strike: 2_490_000 })
    await choose('straddle')
    expect(onSource).toHaveBeenLastCalledWith({ kind: 'straddle', strike: 2_490_000 })
  })

  it('needs no strike for the ATM straddle, the VIX and the spot', async () => {
    picker({ source: { kind: 'ce', strike: ATM } })
    for (const kind of ['atm_straddle', 'atm_iv', 'vix', 'spot']) {
      await choose(kind)
      expect(onSource).toHaveBeenLastCalledWith({ kind })
      expect(screen.queryByLabelText('Strike')).not.toBeInTheDocument()
    }
  })

  it('takes the middle strike while the spot is unknown', async () => {
    picker({ spot: null })
    await choose('ce')
    expect(onSource).toHaveBeenLastCalledWith({ kind: 'ce', strike: ATM })
  })

  it('asks for no strike on a day that has none', async () => {
    picker({ strikes: [] })
    await choose('ce')
    expect(onSource).not.toHaveBeenCalled()
    expect(chartOf()).toHaveValue('spot')
  })

  it("draws a strategy's leg, named by its number from 1 and its side, its strike still the user's to change", async () => {
    picker({ legs: [{ leg: 0, instrument: HIGHER_CE, sold: true }, { leg: 1, instrument: PE, sold: false }, { leg: 2, instrument: FUTURE, sold: false }] })
    const legs = within(screen.getByRole('group', { name: "The strategy's legs" }))
    expect(legs.getAllByRole('option').map((each) => each.textContent)).toEqual([
      '\u25bc Sell \u00b7 Leg 1: NIFTY 25,050 CE',
      '\u25bc Sell \u00b7 Leg 1: NIFTY 25,050 CE IV',
      '\u25b2 Buy \u00b7 Leg 2: NIFTY 25,000 PE',
      '\u25b2 Buy \u00b7 Leg 2: NIFTY 25,000 PE IV',
    ])
    expect(legs.getAllByRole('option').map((each) => each.dataset.side)).toEqual(['sell', 'sell', 'buy', 'buy'])
    await userEvent.selectOptions(chartOf(), '\u25b2 Buy \u00b7 Leg 2: NIFTY 25,000 PE IV')
    expect(onSource).toHaveBeenLastCalledWith({ kind: 'pe_iv', strike: ATM })
    await userEvent.selectOptions(chartOf(), '\u25bc Sell \u00b7 Leg 1: NIFTY 25,050 CE')
    expect(onSource).toHaveBeenLastCalledWith({ kind: 'ce', strike: HIGHER })
    expect(chartOf().selectedOptions[0]).toHaveTextContent('CE at a strike')
    expect(screen.getByLabelText('Strike')).toHaveValue(String(HIGHER))
  })

  it("keeps the strike's list when the strike is a leg's", async () => {
    picker({ source: { kind: 'ce', strike: ATM }, legs: [{ leg: 0, instrument: CE, sold: true }] })
    expect(chartOf().selectedOptions[0]).toHaveTextContent('CE at a strike')
    await userEvent.selectOptions(screen.getByLabelText('Strike'), String(HIGHER))
    expect(onSource).toHaveBeenLastCalledWith({ kind: 'ce', strike: HIGHER })
  })

  it('greys out the straddles and options on a day without an option chain, and says why', () => {
    picker({ chained: false, strikes: [] })
    for (const name of ['ATM straddle', 'Straddle at a strike', 'CE at a strike', 'PE at a strike', 'ATM IV', 'CE IV at a strike']) {
      expect(within(chartOf()).getByRole('option', { name })).toBeDisabled()
    }
    expect(screen.getByRole('group', { name: 'Implied volatility, no option chain on a stock' })).toBeInTheDocument()
    expect(screen.getByRole('group', { name: 'Straddle, no option chain on a stock' })).toBeInTheDocument()
    expect(screen.getByRole('group', { name: 'Option, no option chain on a stock' })).toBeInTheDocument()
    expect(within(chartOf()).getByRole('option', { name: 'NIFTY spot' })).toBeEnabled()
    expect(within(chartOf()).getByRole('option', { name: 'India VIX' })).toBeEnabled()
  })

  it("offers the day's futures by their expiry and draws the one chosen, with no search", async () => {
    picker({ futures: [FUTURE] })
    const future = within(chartOf()).getByRole('option', { name: 'NIFTY future 2026-11-24' })
    expect(future.closest('optgroup')).toHaveAttribute('label', 'Futures')
    await choose(`future ${FUTURE.key}`)
    expect(onSource).toHaveBeenLastCalledWith({ kind: 'future', security: FUTURE })
    expect(chartOf()).toHaveValue(`future ${FUTURE.key}`)
    expect(screen.queryByLabelText('Find a security')).not.toBeInTheDocument()
    expect(screen.queryByLabelText('Strike')).not.toBeInTheDocument()
  })

  it('names no ATM strike while the spot is unknown', () => {
    picker({ source: { kind: 'ce', strike: ATM }, spot: null })
    expect(optionsOf('Strike').some((text) => text?.includes('ATM'))).toBe(false)
  })

  it('closes its search when another chart is chosen for it from elsewhere', async () => {
    const at = { underlying: 'NIFTY', date: DAY, strikes: CHAIN.strikes, spot: ATM, legs: [], chained: true, futures: [], onSource }
    const { rerender } = render(<SourcePicker {...at} source={{ kind: 'spot' }} />, { wrapper: Client })
    await choose('security')
    expect(screen.getByLabelText('Find a security')).toBeInTheDocument()
    rerender(<SourcePicker {...at} source={{ kind: 'pe', strike: ATM }} />)
    expect(screen.queryByLabelText('Find a security')).not.toBeInTheDocument()
    expect(chartOf()).toHaveValue('pe')
  })

  it('finds another security by two letters and draws it only once it is chosen', async () => {
    picker()
    await choose('security')
    expect(onSource).not.toHaveBeenCalled()
    expect(optionsOf('Security')).toEqual(['type two letters'])
    expect(screen.getByLabelText('Underlying to search')).toHaveValue('NIFTY')
    await userEvent.type(screen.getByLabelText('Find a security'), 'N')
    expect(sent).toEqual([])
    await userEvent.type(screen.getByLabelText('Find a security'), 'IFTY fut')
    await screen.findByRole('option', { name: 'NIFTY future 2026-11-24' })
    expect(screen.getByRole('option', { name: 'NIFTY future 2026-11-24' })).toHaveValue(FUTURE.key)
    await userEvent.selectOptions(screen.getByLabelText('Security'), FUTURE.key)
    expect(onSource).toHaveBeenCalledExactlyOnceWith({ kind: 'security', security: FUTURE })
    expect(chartOf()).toHaveValue('security')
    expect(sent.at(-1)?.path).toBe(SEARCHED)
  })

  it('searches the underlying typed in, upper-cased and trimmed', async () => {
    picker()
    await choose('security')
    const named = screen.getByLabelText('Underlying to search')
    await userEvent.clear(named)
    await userEvent.type(named, ' banknifty ')
    await userEvent.type(screen.getByLabelText('Find a security'), 'NIFTY fut')
    expect(await screen.findByRole('option', { name: 'BANKNIFTY future 2026-11-24' })).toBeInTheDocument()
    expect(sent.at(-1)?.path).toBe(BANK_SEARCHED)
    expect(sent.every((each) => each.path.includes('?underlying=BANKNIFTY&date='))).toBe(true)
  })

  it('says the securities could not be read', async () => {
    picker()
    await choose('security')
    await userEvent.type(screen.getByLabelText('Find a security'), 'NIFTY oops')
    expect(await screen.findByRole('alert')).toHaveTextContent('The securities could not be read')
  })

  it('keeps the chosen security on offer, and leaves the search for the spot', async () => {
    picker({ source: { kind: 'security', security: CE } })
    expect(optionsOf('Security')).toEqual(['choose one', 'NIFTY 25,000 CE 2026-11-03'])
    expect(screen.getByLabelText('Security')).toHaveValue(CE.key)
    await choose('spot')
    expect(onSource).toHaveBeenLastCalledWith({ kind: 'spot' })
    expect(screen.queryByLabelText('Find a security')).not.toBeInTheDocument()
  })
})

describe("the strategy's charts", () => {
  it('offers Strategy MTM and each condition chart while a strategy is attached', async () => {
    picker({ strategy: true })
    const group = within(chartOf()).getByRole('group', { name: 'The strategy' })
    expect(within(group).getAllByRole('option').map((option) => option.textContent)).toEqual(['Strategy MTM, gross', 'Exit 1: rsi(spot, 14) < 30'])
    await userEvent.selectOptions(chartOf(), 'condition:exit:0:0')
    expect(onSource).toHaveBeenLastCalledWith({ kind: 'condition', key: 'exit:0:0', label: 'Exit 1: rsi(spot, 14) < 30' })
    await userEvent.selectOptions(chartOf(), 'Strategy MTM, gross')
    expect(onSource).toHaveBeenLastCalledWith({ kind: 'strategy_mtm' })
  })

  it("offers each side's own book beside Strategy MTM when each side keeps a book of its own", async () => {
    picker({ strategy: true, source: { kind: 'strategy_mtm' }, books: [0, 1] })
    expect(optionsOf('Book')).toEqual(['Whole day', "Side 1's book", "Side 2's book"])
    await userEvent.selectOptions(screen.getByLabelText('Book'), "Side 2's book")
    expect(onSource).toHaveBeenLastCalledWith({ kind: 'strategy_mtm', side: 1 })
    expect(chartOf()).toHaveValue('strategy_mtm')
    expect(screen.getByLabelText('Book')).toHaveValue('1')
    await userEvent.selectOptions(screen.getByLabelText('Book'), 'Whole day')
    expect(onSource).toHaveBeenLastCalledWith({ kind: 'strategy_mtm' })
    await choose('spot')
    expect(screen.queryByLabelText('Book')).toBeNull()
  })

  it('offers no book with one shared book', () => {
    picker({ strategy: true, source: { kind: 'strategy_mtm' } })
    expect(screen.queryByLabelText('Book')).toBeNull()
  })

  it('offers neither without a strategy', () => {
    picker()
    expect(within(chartOf()).queryByRole('group', { name: 'The strategy' })).toBeNull()
  })
})
