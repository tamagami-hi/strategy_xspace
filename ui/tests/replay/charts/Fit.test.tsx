import { act } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { remembered } from '../../../src/replay/charts/layouts'
import { SPOT, drawn, pane, watched } from '../chartPage'
import { state } from '../fixtures'
import { BAR_WIDTH, resetCharts } from '../lightweightCharts'

vi.mock('lightweight-charts', async () => (await import('../lightweightCharts')).fakeCharts())

function frameOf() {
  const frame = pane('1').getByRole('img', { name: SPOT }).parentElement
  if (frame === null) {
    throw new Error('the chart has no frame')
  }
  return frame
}

function fitButton() {
  return pane('1').getByRole('button', { name: 'Fit' })
}

async function shown() {
  const watching = await watched()
  watching.send(['state', state(120)])
  return { ...watching, chart: await drawn(SPOT) }
}

describe('Fit, which keeps the whole day in view', () => {
  beforeEach(() => {
    localStorage.clear()
    resetCharts()
  })

  it('stays on once pressed and fits the whole day again at every new bar', async () => {
    const { chart, send } = await shown()
    await userEvent.click(fitButton())
    expect(fitButton()).toHaveAttribute('aria-pressed', 'true')
    const fitted = chart.scale.fitContent.mock.calls.length
    expect(fitted).toBeGreaterThan(0)
    send(['state', state(240)])
    await vi.waitFor(() => expect(chart.scale.fitContent.mock.calls.length).toBeGreaterThan(fitted))
    await userEvent.click(fitButton())
    expect(fitButton()).toHaveAttribute('aria-pressed', 'false')
    const stopped = chart.scale.fitContent.mock.calls.length
    const bars = chart.data().length
    send(['state', state(360)])
    await vi.waitFor(() => expect(chart.data().length).toBeGreaterThan(bars))
    expect(chart.scale.fitContent.mock.calls.length).toBe(stopped)
  })

  it('turns off when the chart is dragged or zoomed by hand, or sent to its latest bar', async () => {
    await shown()
    await userEvent.click(fitButton())
    act(() => {
      frameOf().dispatchEvent(new MouseEvent('pointerdown', { clientX: 10 * BAR_WIDTH, clientY: 100, buttons: 1, bubbles: true }))
      frameOf().dispatchEvent(new MouseEvent('pointermove', { clientX: 20 * BAR_WIDTH, clientY: 100, buttons: 1, bubbles: true }))
    })
    expect(fitButton()).toHaveAttribute('aria-pressed', 'false')
    await userEvent.click(fitButton())
    act(() => {
      frameOf().dispatchEvent(new WheelEvent('wheel', { deltaY: -100, bubbles: true }))
    })
    expect(fitButton()).toHaveAttribute('aria-pressed', 'false')
    await userEvent.click(fitButton())
    await userEvent.click(pane('1').getByRole('button', { name: 'Latest' }))
    expect(fitButton()).toHaveAttribute('aria-pressed', 'false')
  })

  it('stays on through a plain click on the chart and a measure with Shift held', async () => {
    await shown()
    await userEvent.click(fitButton())
    act(() => {
      frameOf().dispatchEvent(new MouseEvent('pointerdown', { clientX: 10 * BAR_WIDTH, clientY: 100, buttons: 1, bubbles: true }))
      frameOf().dispatchEvent(new MouseEvent('pointerup', { clientX: 10 * BAR_WIDTH, clientY: 100, bubbles: true }))
      const held = { clientY: 100, buttons: 1, shiftKey: true, bubbles: true }
      frameOf().dispatchEvent(new MouseEvent('pointerdown', { ...held, clientX: 10 * BAR_WIDTH }))
      frameOf().dispatchEvent(new MouseEvent('pointermove', { ...held, clientX: 20 * BAR_WIDTH }))
      frameOf().dispatchEvent(new MouseEvent('pointerup', { ...held, clientX: 20 * BAR_WIDTH }))
    })
    expect(fitButton()).toHaveAttribute('aria-pressed', 'true')
  })

  it('is remembered with the pane, as its timeframe is', async () => {
    await shown()
    await userEvent.click(fitButton())
    expect(remembered().looks[0]).toMatchObject({ width: 60, fit: true })
  })
})
