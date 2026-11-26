import { act, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { SPOT, drawn, pane, watched } from '../chartPage'
import { state } from '../fixtures'
import { BAR_WIDTH, PRICE_TOP, resetCharts } from '../lightweightCharts'

vi.mock('lightweight-charts', async () => (await import('../lightweightCharts')).fakeCharts())

function frameOf() {
  const canvas = pane('1').getByRole('img', { name: SPOT })
  const frame = canvas.parentElement
  if (frame === null) {
    throw new Error('the chart has no frame')
  }
  return frame
}

function at(bar: number, price: number, more: MouseEventInit = {}): MouseEventInit {
  return { clientX: bar * BAR_WIDTH, clientY: PRICE_TOP - price, bubbles: true, cancelable: true, ...more }
}

function drag(from: MouseEventInit, to: MouseEventInit) {
  const frame = frameOf()
  act(() => {
    frame.dispatchEvent(new MouseEvent('pointerdown', from))
    frame.dispatchEvent(new MouseEvent('pointermove', to))
    frame.dispatchEvent(new MouseEvent('pointerup', to))
  })
}

async function shown() {
  const { send } = await watched()
  send(['state', state(1_800)])
  return drawn(SPOT)
}

function measuredLabel() {
  return pane('1').queryByRole('status', { name: 'Measured' })
}

describe('the measure tool', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('measures from where the drag starts to where it ends, once, and Escape clears it', async () => {
    const chart = await shown()
    const tool = pane('1').getByRole('button', { name: 'Measure' })
    await userEvent.click(tool)
    expect(tool).toHaveAttribute('aria-pressed', 'true')
    drag(at(10, 24_000), at(25, 24_120.5))
    expect(measuredLabel()).toHaveTextContent('+120.50 (+0.50%)')
    expect(measuredLabel()).toHaveTextContent('15 bars, 15m')
    expect(measuredLabel()).toHaveAttribute('data-rising', 'true')
    expect(tool).toHaveAttribute('aria-pressed', 'false')
    expect(chart.applyOptions).toHaveBeenCalledWith({ handleScroll: false, handleScale: false })
    expect(chart.applyOptions).toHaveBeenLastCalledWith({ handleScroll: true, handleScale: true })
    await userEvent.keyboard('{Escape}')
    expect(measuredLabel()).not.toBeInTheDocument()
  })

  it('measures a fall with Shift held and no tool, and a plain click clears it', async () => {
    await shown()
    drag(at(30, 24_100, { shiftKey: true }), at(20, 24_051.8, { shiftKey: true }))
    expect(measuredLabel()).toHaveTextContent('-48.20 (-0.20%)')
    expect(measuredLabel()).toHaveTextContent('10 bars, 10m')
    expect(measuredLabel()).toHaveAttribute('data-rising', 'false')
    act(() => {
      frameOf().dispatchEvent(new MouseEvent('pointerdown', at(5, 24_000)))
    })
    expect(measuredLabel()).not.toBeInTheDocument()
  })

  it('leaves the chart to pan when neither the tool nor Shift is on', async () => {
    const chart = await shown()
    drag(at(10, 24_000), at(25, 24_120))
    expect(measuredLabel()).not.toBeInTheDocument()
    expect(chart.applyOptions).not.toHaveBeenCalledWith({ handleScroll: false, handleScale: false })
  })

  it('disarms on Escape, and leaves a measurement alone when another control took the Escape', async () => {
    await shown()
    const tool = pane('1').getByRole('button', { name: 'Measure' })
    await userEvent.click(tool)
    await userEvent.keyboard('{Escape}')
    expect(tool).toHaveAttribute('aria-pressed', 'false')
    drag(at(10, 24_000, { shiftKey: true }), at(25, 24_120, { shiftKey: true }))
    act(() => {
      const taken = new KeyboardEvent('keydown', { key: 'Escape', bubbles: true, cancelable: true })
      taken.preventDefault()
      window.dispatchEvent(taken)
    })
    expect(measuredLabel()).toBeInTheDocument()
  })

  it('clears a measurement when the chart changes its bars', async () => {
    await shown()
    drag(at(10, 24_000, { shiftKey: true }), at(25, 24_120, { shiftKey: true }))
    expect(measuredLabel()).toBeInTheDocument()
    await userEvent.click(within(pane('1').getByRole('group', { name: 'Timeframe' })).getByRole('button', { name: '5m' }))
    expect(measuredLabel()).not.toBeInTheDocument()
  })
})
