import { act } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { chartTime } from '../../../src/charts/chartTime'
import { remembered } from '../../../src/replay/charts/layouts'
import { SPOT, drawn, pane, watched } from '../chartPage'
import { T0, at, state } from '../fixtures'
import { BAR_WIDTH, type FakeChart, resetCharts } from '../lightweightCharts'

vi.mock('lightweight-charts', async () => (await import('../lightweightCharts')).fakeCharts())

function frameOf() {
  const frame = pane('1').getByRole('img', { name: SPOT }).parentElement
  if (frame === null) {
    throw new Error('the chart has no frame')
  }
  return frame
}

const LAST_MINUTE_OF_THE_DAY = at(22_440)

function barsOf(chart: FakeChart) {
  return chart.data().filter((datum) => datum.close !== undefined)
}

function wholeDay(chart: FakeChart) {
  return { from: 0, to: chart.times().length - 1 }
}

function dragTheFrame() {
  act(() => {
    frameOf().dispatchEvent(new MouseEvent('pointerdown', { clientX: 10 * BAR_WIDTH, clientY: 100, buttons: 1, bubbles: true }))
    frameOf().dispatchEvent(new MouseEvent('pointermove', { clientX: 10 * BAR_WIDTH, clientY: 160, buttons: 1, bubbles: true }))
  })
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

  it('frames the whole day from its first bar to its last second while the replay is early, and draws each bar into it', async () => {
    const { chart, send } = await shown()
    await userEvent.click(fitButton())
    const day = chart.times()
    expect([day.at(0), day.at(-1)]).toEqual([chartTime(T0), chartTime(LAST_MINUTE_OF_THE_DAY)])
    expect(chart.scale.setVisibleLogicalRange).toHaveBeenLastCalledWith(wholeDay(chart))
    const bars = barsOf(chart).length
    send(['state', state(240)])
    await vi.waitFor(() => expect(barsOf(chart).length).toBeGreaterThan(bars))
    expect(chart.data().at(-1)?.time).toBe(chartTime(at(180)))
    expect(chart.times()).toEqual(day)
    expect(chart.scale.setVisibleLogicalRange).toHaveBeenLastCalledWith({ from: 0, to: day.length - 1 })
  })

  it('stays on once pressed and frames the whole day again at every new bar, until it is pressed again', async () => {
    const { chart, send } = await shown()
    await userEvent.click(fitButton())
    expect(fitButton()).toHaveAttribute('aria-pressed', 'true')
    const framed = chart.scale.setVisibleLogicalRange.mock.calls.length
    expect(framed).toBeGreaterThan(0)
    send(['state', state(240)])
    await vi.waitFor(() => expect(chart.scale.setVisibleLogicalRange.mock.calls.length).toBeGreaterThan(framed))
    await userEvent.click(fitButton())
    expect(fitButton()).toHaveAttribute('aria-pressed', 'false')
    const stopped = chart.scale.setVisibleLogicalRange.mock.calls.length
    const bars = chart.data().length
    send(['state', state(360)])
    await vi.waitFor(() => expect(chart.data().length).toBeGreaterThan(bars))
    expect(chart.scale.setVisibleLogicalRange.mock.calls.length).toBe(stopped)
    expect(chart.scale.fitContent).not.toHaveBeenCalled()
  })

  it('fits the prices drawn again once pressed after a drag of the price axis, and keeps fitting them as bars arrive', async () => {
    const { chart, send } = await shown()
    await userEvent.click(fitButton())
    dragTheFrame()
    chart.priceScale('right').applyOptions({ autoScale: false })
    expect(fitButton()).toHaveAttribute('aria-pressed', 'false')
    await userEvent.click(fitButton())
    expect(chart.autoScaled()).toBe(true)
    chart.priceScale('right').applyOptions({ autoScale: false })
    send(['state', state(240)])
    await vi.waitFor(() => expect(chart.autoScaled()).toBe(true))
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
