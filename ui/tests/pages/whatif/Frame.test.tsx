import { cleanup, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Content } from '../../../src/whatif/contents'
import { POINTED, drawn } from '../../whatif/StandInChart'
import { LOOK, bigNames, card, drawnNames, keep, keptCharts, names, remembered, settle, start, startAndDraw } from './desk'

const opened = vi.hoisted(() => ({ tabs: [] as string[] }))

vi.mock('../../../src/whatif/WhatIfChart', () => import('../../whatif/StandInChart'))
vi.mock('../../../src/pages/whatif/parts', () => ({
  PARTS: [
    ['lines', 'Lines', undefined],
    ['turns', 'Turns', 'Days that turn'],
  ].map(([id, title, words]) => ({
    id,
    title,
    words,
    Body: ({ onChart }: { onChart: (contract: string) => void }) => {
      opened.tabs.push(String(id))
      return (
        <button type="button" onClick={() => onChart('pe:1410000')}>
          The 14,100 PE as a chart
        </button>
      )
    },
  })),
}))

const SPOT: Content = { kind: 'spot' }
const STRADDLE: Content = { kind: 'atm_straddle' }
const IV: Content = { kind: 'atm_iv' }
const VIX: Content = { kind: 'vix' }
const PUTS: Content[] = [-4, -3, -2, -1, 0, 1, 2, 3].map((steps) => ({ kind: 'pe', steps }))
const TWELVE = [SPOT, STRADDLE, IV, VIX, ...PUTS]

beforeEach(() => {
  localStorage.clear()
  opened.tabs = []
})

async function lay(name: string) {
  await userEvent.click(screen.getByRole('button', { name }))
}

describe('the big charts', () => {
  it('are the spot above the at-the-money straddle at first, with the at-the-money IV in the column', async () => {
    const { strays } = await start()
    expect(names()).toEqual(['NIFTY spot', 'NIFTY ATM straddle', 'NIFTY ATM IV'])
    expect(bigNames()).toEqual(['NIFTY spot', 'NIFTY ATM straddle'])
    expect(remembered()).toMatchObject({ layout: 'rows', bigPart: 70 })
    expect(strays).toEqual([])
  })

  it('become four and two again without a chart changing its place, and an empty place offers one', async () => {
    await start()
    await lay('Four charts')
    expect(names()).toEqual(['NIFTY spot', 'NIFTY ATM straddle', 'NIFTY ATM IV'])
    expect(bigNames()).toHaveLength(3)
    const offers = screen.getAllByRole('button', { name: 'Add a chart' })
    expect(offers).toHaveLength(2)
    await userEvent.click(offers[0])
    expect(bigNames()).toEqual(['NIFTY spot', 'NIFTY ATM straddle', 'NIFTY ATM IV', 'NIFTY 14,200 CE'])
    await lay('Two charts, one above the other')
    expect(names()).toEqual(['NIFTY spot', 'NIFTY ATM straddle', 'NIFTY ATM IV', 'NIFTY 14,200 CE'])
    expect(bigNames()).toEqual(['NIFTY spot', 'NIFTY ATM straddle'])
    expect(screen.queryByRole('button', { name: /two small|three/i })).not.toBeInTheDocument()
  })

  it('open at 70 to 30, and a line that was moved stands there again after a reload', async () => {
    const line = () => screen.getByRole('separator', { name: 'The line between the big charts and the column' })
    await start()
    expect(line()).toHaveAttribute('aria-valuenow', '70')
    line().focus()
    await userEvent.keyboard('{ArrowLeft}{ArrowLeft}')
    expect(line()).toHaveAttribute('aria-valuenow', '68')
    cleanup()
    await start()
    expect(line()).toHaveAttribute('aria-valuenow', '68')
  })

  it('stand again after a reload in the same layout and order, each with its look', async () => {
    await start()
    await lay('One chart')
    await userEvent.selectOptions(card('NIFTY ATM IV').getByRole('combobox', { name: 'Timeframe' }), '300')
    await userEvent.click(card('NIFTY ATM IV').getByRole('button', { name: 'Move NIFTY ATM IV up' }))
    cleanup()
    await start()
    expect(names()).toEqual(['NIFTY spot', 'NIFTY ATM IV', 'NIFTY ATM straddle'])
    expect(bigNames()).toEqual(['NIFTY spot'])
    expect(card('NIFTY ATM IV').getByRole('combobox', { name: 'Timeframe' })).toHaveValue('300')
    expect(remembered().charts.map((each) => each.look)).toEqual([LOOK, { width: 300, style: 'candles' }, LOOK])
  })
})

describe('the swap', () => {
  it('exchanges a small chart with the lowest big one, each with its look, and names it', async () => {
    keep([SPOT, STRADDLE, IV, VIX])
    await start()
    await userEvent.click(card('India VIX').getByRole('button', { name: 'Line' }))
    await userEvent.click(screen.getByRole('button', { name: 'Swap India VIX with NIFTY ATM straddle' }))
    expect(names()).toEqual(['NIFTY spot', 'India VIX', 'NIFTY ATM IV', 'NIFTY ATM straddle'])
    expect(remembered().charts.map((each) => each.look)).toEqual([LOOK, { width: 60, style: 'line' }, LOOK, LOOK])
    expect(screen.getByRole('button', { name: 'Swap NIFTY ATM straddle with India VIX' })).toHaveFocus()
  })

  it('takes the big one last pointed at, and lets the spot go into the column and come back', async () => {
    await start()
    await userEvent.hover(screen.getByRole('region', { name: /: NIFTY spot$/ }))
    await userEvent.click(screen.getByRole('button', { name: 'Swap NIFTY ATM IV with NIFTY spot' }))
    expect(names()).toEqual(['NIFTY ATM IV', 'NIFTY ATM straddle', 'NIFTY spot'])
    await userEvent.click(screen.getByRole('button', { name: 'Swap NIFTY spot with NIFTY ATM straddle' }))
    expect(names()).toEqual(['NIFTY ATM IV', 'NIFTY spot', 'NIFTY ATM straddle'])
  })
})

describe('the spot', () => {
  it('can be neither removed nor turned into another, and says so', async () => {
    await start()
    const remove = screen.getByRole('button', { name: 'Remove NIFTY spot' })
    expect(remove).toHaveAttribute('aria-disabled', 'true')
    expect(remove).toHaveAttribute('title', 'The spot is always on the page')
    await userEvent.click(remove)
    expect(keptCharts()).toEqual(['spot', 'atm_straddle', 'atm_iv'])
    expect(card('NIFTY spot').queryByRole('combobox', { name: 'Chart of' })).not.toBeInTheDocument()
    const choice = card('NIFTY ATM straddle').getByRole('combobox', { name: 'Chart of' })
    expect(within(choice).getAllByRole('option').map((each) => (each as HTMLOptionElement).value)).not.toContain('spot')
  })
})

describe('the charts of the column', () => {
  it('move among themselves alone, with the reader kept on the button', async () => {
    keep([SPOT, STRADDLE, IV, VIX])
    await start()
    const up = screen.getByRole('button', { name: 'Move NIFTY ATM IV up' })
    expect(up).toHaveAttribute('aria-disabled', 'true')
    expect(up).toHaveAttribute('title', 'It is the first small chart already')
    await userEvent.click(up)
    expect(keptCharts()).toEqual(['spot', 'atm_straddle', 'atm_iv', 'vix'])
    screen.getByRole('button', { name: 'Move India VIX up' }).focus()
    await userEvent.keyboard('{Enter}')
    expect(keptCharts()).toEqual(['spot', 'atm_straddle', 'vix', 'atm_iv'])
    expect(screen.getByRole('button', { name: 'Move India VIX up' })).toHaveFocus()
    expect(screen.getByRole('button', { name: 'Move NIFTY ATM IV down' })).toHaveAttribute('title', 'It is the last chart already')
    expect(card('NIFTY spot').queryByRole('button', { name: /^Move/ })).not.toBeInTheDocument()
  })

  it('close up when one goes, and the first of them takes the place of a big one that goes', async () => {
    keep([SPOT, STRADDLE, IV, VIX])
    await start()
    await userEvent.click(screen.getByRole('button', { name: 'Remove NIFTY ATM straddle' }))
    expect(bigNames()).toEqual(['NIFTY spot', 'NIFTY ATM IV'])
    expect(screen.getByRole('button', { name: 'Remove NIFTY ATM IV' })).toHaveFocus()
    await userEvent.click(screen.getByRole('button', { name: 'Remove India VIX' }))
    expect(names()).toEqual(['NIFTY spot', 'NIFTY ATM IV'])
    expect(screen.getByRole('button', { name: 'Remove NIFTY ATM IV' })).toHaveFocus()
  })

  it('grow at their end, with the reader on the new one', async () => {
    await start()
    const plus = screen.getByRole('button', { name: 'Add a chart' })
    expect([plus.title, plus.textContent, plus.querySelectorAll('svg').length]).toEqual(['Add a chart', '', 1])
    expect(plus.previousElementSibling).toBe(screen.getByRole('region', { name: 'Chart 3 of 3: NIFTY ATM IV' }))
    await userEvent.click(plus)
    expect(names().at(-1)).toBe('NIFTY 14,200 CE')
    expect(screen.getByRole('region', { name: 'Chart 4 of 4: NIFTY 14,200 CE' })).toHaveFocus()
  })

  it('show what is chosen in their place, and remember a strike as its distance', async () => {
    await start()
    await userEvent.selectOptions(card('NIFTY ATM IV').getByRole('combobox', { name: 'Chart of' }), 'pe')
    await userEvent.selectOptions(card('NIFTY 14,200 PE').getByRole('combobox', { name: 'Strike' }), '1410000')
    expect(names()).toEqual(['NIFTY spot', 'NIFTY ATM straddle', 'NIFTY 14,100 PE'])
    expect(keptCharts()).toEqual(['spot', 'atm_straddle', 'pe -2'])
    expect(card('NIFTY 14,100 PE').getByText('2 strikes below the money at the start')).toBeInTheDocument()
  })

  it('draw another content anew, and go on as they are when only their bars change', async () => {
    await start()
    const drawn = () => screen.getByRole('img', { name: /^Drawn: NIFTY (ATM straddle|14,200 PE)$/ })
    const first = drawn()
    await userEvent.selectOptions(card('NIFTY ATM straddle').getByRole('combobox', { name: 'Timeframe' }), '300')
    expect(drawn()).toBe(first)
    await userEvent.selectOptions(card('NIFTY ATM straddle').getByRole('combobox', { name: 'Chart of' }), 'pe')
    expect(drawn()).not.toBe(first)
  })

  it('offer what a path can price and India VIX, and no candle finer than the day holds', async () => {
    keep([SPOT, STRADDLE, VIX])
    await start()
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
    const fine = card('India VIX').getByRole('option', { name: '5s' })
    expect(fine).toBeDisabled()
    expect(fine).toHaveAttribute('title', 'a candle day holds one-minute candles, so nothing finer is drawn')
  })

  it('keep a chart whose strike this day does not list, with the reason in its place', async () => {
    keep([SPOT, STRADDLE, { kind: 'pe', steps: -40 }])
    const { screens, pictures } = await startAndDraw()
    screens.show(() => true)
    await settle()
    expect(screen.getByText('This day lists no strike 40 below the money at the start.')).toBeInTheDocument()
    expect(pictures.asked).toEqual([['spot', 'atm_straddle']])
    await userEvent.click(screen.getByRole('button', { name: 'Show the strike at the money instead' }))
    expect(names().at(-1)).toBe('NIFTY 14,200 PE')
  })
})

describe('what is drawn and asked', () => {
  it("is the big charts and those near in the column, by the column's own box", async () => {
    keep(TWELVE)
    const { pictures, screens } = await startAndDraw()
    expect(names()).toHaveLength(12)
    expect(drawnNames()).toEqual(['NIFTY spot', 'NIFTY ATM straddle'])
    expect(pictures.asked).toEqual([['spot', 'atm_straddle']])
    expect(screens.roots()).toEqual([screen.getByRole('tabpanel', { name: 'Charts' })])
    expect(screens.margins()).toEqual(['100% 0%'])
    screens.show((at) => at < 3)
    await settle()
    expect(drawnNames()).toEqual(['NIFTY spot', 'NIFTY ATM straddle', 'NIFTY ATM IV', 'India VIX', 'NIFTY 14,000 PE'])
    expect(pictures.asked.at(-1)).toEqual(['spot', 'atm_straddle', 'pe:1400000'])
    screens.show((at) => at === 9)
    await settle()
    expect(pictures.asked.at(-1)).toEqual(['spot', 'atm_straddle', 'pe:1435000'])
    expect(drawnNames()).toHaveLength(3)
  })

  it('is the big charts alone while another tab is open, and a tab that is not open is not there', async () => {
    keep(TWELVE)
    const { pictures, screens, strays } = await startAndDraw()
    screens.show((at) => at < 3)
    await settle()
    expect(opened.tabs).toEqual([])
    await userEvent.click(screen.getByRole('tab', { name: 'Turns' }))
    await settle()
    expect([...new Set(opened.tabs)]).toEqual(['turns'])
    expect(screen.getByRole('tab', { name: 'Turns' })).toHaveAttribute('title', 'Days that turn')
    expect(screen.getByRole('heading', { name: 'Days that turn' })).toBeInTheDocument()
    expect(drawnNames()).toEqual(['NIFTY spot', 'NIFTY ATM straddle'])
    expect(pictures.asked.at(-1)).toEqual(['spot', 'atm_straddle'])
    expect(strays).toEqual([])
  })

  it('takes a contract that a tab names as the last chart, once', async () => {
    await start()
    await userEvent.click(screen.getByRole('tab', { name: 'Lines' }))
    await userEvent.click(screen.getByRole('button', { name: 'The 14,100 PE as a chart' }))
    await userEvent.click(screen.getByRole('button', { name: 'The 14,100 PE as a chart' }))
    expect(keptCharts()).toEqual(['spot', 'atm_straddle', 'atm_iv', 'pe -2'])
  })

  it('has one pointer, left and right, and a move of it renders no chart', async () => {
    const { screens } = await startAndDraw()
    screens.show(() => true)
    await settle()
    const before = drawn.times
    await userEvent.click(screen.getByRole('button', { name: 'Point on NIFTY ATM IV' }))
    expect(screen.getAllByTestId('pointed').map((each) => each.textContent)).toEqual([POINTED, POINTED, POINTED].map(String))
    await userEvent.click(screen.getByRole('button', { name: 'Leave NIFTY ATM IV' }))
    expect(screen.getAllByTestId('pointed').map((each) => each.textContent)).toEqual(['nowhere', 'nowhere', 'nowhere'])
    expect(drawn.times).toBe(before)
  })
})

describe('what the browser remembers', () => {
  it('is under its own key alone, with what the replay page keeps as it was', async () => {
    localStorage.setItem('strategyspace.replay.charts', '{"layout":"columns"}')
    const before = { ...localStorage }
    await start()
    await lay('Four charts')
    const changed = Object.keys(localStorage).filter((key) => localStorage.getItem(key) !== before[key])
    expect(changed).toEqual(['strategyspace.whatif'])
  })
})
