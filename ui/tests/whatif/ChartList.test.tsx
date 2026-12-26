import { act, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it } from 'vitest'
import { ChartList } from '../../src/whatif/ChartList'
import { type Content, type Ladder, askedCharts } from '../../src/whatif/contents'
import { pointer } from '../../src/whatif/pointer'
import { useChartList } from '../../src/whatif/useChartList'
import { useNearby } from '../../src/whatif/useNearby'
import { StandInChart } from './StandInChart'
import { stubIntersections } from './intersection'

const KEY = 'strategyspace.whatif'
const ATM = 1_420_000
const GAP = 5_000
const LADDER: Ladder = { strikes: Array.from({ length: 21 }, (_, at) => ATM + (at - 10) * GAP), atm: ATM }
const HIGHER: Ladder = { strikes: LADDER.strikes.map((strike) => strike + 1_000_000), atm: ATM + 1_000_000 }
const TEN = Date.UTC(2021, 1, 1, 4, 30)
const LOOK = { width: 60, style: 'candles' }
const TWELVE: Content[] = [
  { kind: 'atm_straddle' },
  { kind: 'atm_iv' },
  { kind: 'vix' },
  ...[-4, -3, -2, -1, 0, 1, 2, 3, 4].map((steps) => ({ kind: 'pe', steps }) as const),
]

function keep(contents: readonly Content[]) {
  localStorage.setItem(KEY, JSON.stringify({ charts: contents.map((content) => ({ ...content, look: LOOK })) }))
}

function kept() {
  const { charts } = JSON.parse(localStorage.getItem(KEY) ?? '{}') as { charts: { kind: string; steps?: number }[] }
  return charts.map(({ kind, steps }) => (steps === undefined ? kind : `${kind} ${steps}`))
}

function page(ladder: Ladder = LADDER) {
  const seen = { renders: 0, asked: [] as string[] }
  function Page() {
    const list = useChartList()
    const { near, watch } = useNearby()
    seen.renders += 1
    seen.asked = askedCharts(list.charts, near, ladder)
    return (
      <ChartList
        list={list}
        near={near}
        watch={watch}
        day={{ underlying: 'NIFTY', date: '2021-02-01', step: 60, noChain: null, ladder }}
        draw={({ name }) => <StandInChart name={name} points={TEN} onPointer={pointer.put} watchPointer={pointer.watch} />}
      />
    )
  }
  const screens = stubIntersections()
  const view = render(<Page />)
  return { seen, screens, view }
}

function names() {
  return screen.getAllByRole('region', { name: /^Chart \d/ }).map((each) => each.getAttribute('aria-label'))
}

function card(name: string) {
  return within(screen.getByRole('region', { name: new RegExp(`: ${name}$`) }))
}

function pointed() {
  return screen.getAllByTestId('pointed').map((each) => each.textContent)
}

beforeEach(() => localStorage.clear())

describe('the long page of charts', () => {
  it('draws and asks for the charts within one screen, and keeps the place and the name of the rest', () => {
    keep(TWELVE)
    const { seen, screens } = page()
    expect(names()).toHaveLength(12)
    expect(screen.queryAllByRole('img')).toEqual([])
    expect(seen.asked).toEqual([])
    screens.show((at) => at < 4)
    expect(screen.getAllByRole('img').map((each) => each.getAttribute('aria-label'))).toEqual([
      'Drawn: NIFTY ATM straddle',
      'Drawn: NIFTY ATM IV',
      'Drawn: India VIX',
      'Drawn: NIFTY 14,000 PE',
    ])
    expect(seen.asked).toEqual(['atm_straddle', 'atm_iv', 'pe:1400000'])
    expect(screen.getByRole('heading', { name: 'NIFTY 14,400 PE' })).toBeInTheDocument()
    expect(screens.margins()).toEqual(['100% 0%'])
  })

  it('lets go of what is scrolled away and takes up what comes, in one change of what it asks', () => {
    keep(TWELVE)
    const { seen, screens } = page()
    screens.show((at) => at < 4)
    const before = seen.renders
    screens.show((at) => at >= 3 && at < 6)
    expect(seen.asked).toEqual(['pe:1400000', 'pe:1405000', 'pe:1410000'])
    expect(screen.getAllByRole('img')).toHaveLength(3)
    expect(seen.renders).toBe(before + 1)
  })

  it('puts the pointer of one chart on all of them, and renders nothing for it', async () => {
    keep(TWELVE)
    const { seen, screens } = page()
    screens.show((at) => at < 4)
    const before = seen.renders
    await userEvent.click(screen.getByRole('button', { name: 'Point on NIFTY ATM IV' }))
    expect(pointed()).toEqual(Array.from({ length: 4 }, () => String(TEN)))
    await userEvent.click(screen.getByRole('button', { name: 'Leave India VIX' }))
    expect(pointed()).toEqual(Array.from({ length: 4 }, () => 'nowhere'))
    expect(seen.renders).toBe(before)
    act(() => pointer.put(TEN))
    screens.show((at) => at < 5)
    expect(pointed()).toEqual(Array.from({ length: 5 }, () => String(TEN)))
  })

  it('lands a remembered distance on the strike of the day shown, and says how far it is', () => {
    keep([{ kind: 'pe', steps: -4 }, { kind: 'straddle', steps: 1 }])
    const { screens } = page(HIGHER)
    expect(names()).toEqual(['Chart 1 of 2: NIFTY 24,000 PE', 'Chart 2 of 2: NIFTY 24,250 straddle'])
    expect(card('NIFTY 24,000 PE').getByText('4 strikes below the money at the start')).toBeInTheDocument()
    screens.show(() => true)
    expect(card('NIFTY 24,250 straddle').getByRole('combobox', { name: 'Strike' })).toHaveValue('2425000')
  })

  it('keeps a chart whose strike this day does not list, with the reason in its place', async () => {
    keep([{ kind: 'pe', steps: -40 }, { kind: 'atm_iv' }])
    const { seen, screens } = page()
    screens.show(() => true)
    expect(screen.getByText('This day lists no strike 40 below the money at the start.')).toBeInTheDocument()
    expect(seen.asked).toEqual(['atm_iv'])
    expect(screen.getAllByRole('img')).toHaveLength(1)
    expect(kept()).toEqual(['pe -40', 'atm_iv'])
    await userEvent.click(screen.getByRole('button', { name: 'Show the strike at the money instead' }))
    expect(names()[0]).toBe('Chart 1 of 2: NIFTY 14,200 PE')
  })
})

describe('changing the list', () => {
  it('adds the next chart at the end, remembers it and puts the reader on it', async () => {
    const { screens } = page()
    await userEvent.click(screen.getByRole('button', { name: 'Add a chart' }))
    expect(names().at(-1)).toBe('Chart 3 of 3: NIFTY 14,200 CE')
    expect(kept()).toEqual(['atm_straddle', 'atm_iv', 'ce 0'])
    expect(screen.getByRole('region', { name: 'Chart 3 of 3: NIFTY 14,200 CE' })).toHaveFocus()
    screens.show(() => true)
    expect(screen.getAllByRole('img')).toHaveLength(3)
  })

  it('moves a chart with the keyboard and keeps the reader on its button', async () => {
    keep([{ kind: 'atm_straddle' }, { kind: 'atm_iv' }, { kind: 'vix' }])
    page()
    card('India VIX').getByRole('button', { name: 'Move India VIX up' }).focus()
    await userEvent.keyboard('{Enter}')
    expect(kept()).toEqual(['atm_straddle', 'vix', 'atm_iv'])
    expect(screen.getByRole('button', { name: 'Move India VIX up' })).toHaveFocus()
    await userEvent.keyboard(' ')
    expect(kept()).toEqual(['vix', 'atm_straddle', 'atm_iv'])
    const up = screen.getByRole('button', { name: 'Move India VIX up' })
    expect(up).toHaveFocus()
    expect(up).toHaveAttribute('aria-disabled', 'true')
    expect(up).toHaveAttribute('title', 'It is the first chart already')
    await userEvent.keyboard('{Enter}')
    expect(kept()).toEqual(['vix', 'atm_straddle', 'atm_iv'])
    await userEvent.tab()
    await userEvent.keyboard('{Enter}')
    expect(kept()).toEqual(['atm_straddle', 'vix', 'atm_iv'])
    expect(screen.getByRole('button', { name: 'Move India VIX down' })).toHaveFocus()
    expect(screen.getByRole('button', { name: 'Move NIFTY ATM IV down' })).toHaveAttribute('title', 'It is the last chart already')
  })

  it('removes a chart and goes to the one that took its place, then to the way to add one', async () => {
    keep([{ kind: 'atm_straddle' }, { kind: 'atm_iv' }, { kind: 'vix' }])
    page()
    await userEvent.click(screen.getByRole('button', { name: 'Remove NIFTY ATM IV' }))
    expect(names()).toEqual(['Chart 1 of 2: NIFTY ATM straddle', 'Chart 2 of 2: India VIX'])
    expect(screen.getByRole('button', { name: 'Remove India VIX' })).toHaveFocus()
    await userEvent.keyboard('{Enter}')
    expect(screen.getByRole('button', { name: 'Remove NIFTY ATM straddle' })).toHaveFocus()
    await userEvent.keyboard('{Enter}')
    expect(screen.getByRole('button', { name: 'Add a chart' })).toHaveFocus()
    expect(kept()).toEqual([])
    expect(screen.getByText('No chart is on the page. Add one to see a premium or a volatility along the paths.')).toBeInTheDocument()
  })

  it('changes what a chart shows in its place, and remembers the strike as a distance', async () => {
    keep([{ kind: 'atm_straddle' }, { kind: 'atm_iv' }])
    const { seen, screens } = page()
    screens.show(() => true)
    await userEvent.selectOptions(card('NIFTY ATM straddle').getByRole('combobox', { name: 'Chart of' }), 'pe')
    expect(names()[0]).toBe('Chart 1 of 2: NIFTY 14,200 PE')
    await userEvent.selectOptions(card('NIFTY 14,200 PE').getByRole('combobox', { name: 'Strike' }), '1410000')
    expect(names()[0]).toBe('Chart 1 of 2: NIFTY 14,100 PE')
    expect(kept()).toEqual(['pe -2', 'atm_iv'])
    expect(seen.asked).toEqual(['pe:1410000', 'atm_iv'])
    expect(card('NIFTY 14,100 PE').getByRole('combobox', { name: 'Strike' })).toHaveFocus()
  })

  it('offers what a path can price and India VIX, and nothing else', () => {
    keep([{ kind: 'vix' }])
    const { screens } = page()
    screens.show(() => true)
    const choice = card('India VIX').getByRole('combobox', { name: 'Chart of' })
    expect(within(choice).getAllByRole('option').map((each) => (each as HTMLOptionElement).value)).toEqual([
      'vix',
      'atm_straddle',
      'straddle',
      'ce',
      'pe',
      'atm_iv',
      'ce_iv',
      'pe_iv',
    ])
    expect(within(choice).queryAllByRole('option', { name: '' })).toEqual([])
  })

  it('keeps the look of each chart by itself', async () => {
    keep([{ kind: 'atm_straddle' }, { kind: 'atm_iv' }])
    const { screens } = page()
    screens.show(() => true)
    await userEvent.selectOptions(card('NIFTY ATM IV').getByRole('combobox', { name: 'Timeframe' }), '300')
    await userEvent.click(card('NIFTY ATM IV').getByRole('button', { name: 'Line' }))
    const { charts } = JSON.parse(localStorage.getItem(KEY) ?? '{}') as { charts: { look: unknown }[] }
    expect(charts.map((each) => each.look)).toEqual([LOOK, { width: 300, style: 'line' }])
    const fine = card('NIFTY ATM IV').getByRole('option', { name: '5s' })
    expect(fine).toBeDisabled()
    expect(fine).toHaveAttribute('title', 'a candle day holds one-minute candles, so nothing finer is drawn')
  })
})
