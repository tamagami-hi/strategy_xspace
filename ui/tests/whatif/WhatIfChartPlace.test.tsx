import { act, fireEvent, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { chartTime } from '../../src/charts/chartTime'
import type { DaySeries } from '../../src/replay/charts/daySeries'
import { FIRST_SWITCHES } from '../../src/whatif/switches'
import { chartOf, shownCharts } from '../replay/lightweightCharts'
import { lifted } from '../../src/whatif/lifted'
import { MINUTE, OPEN, RANKED, answer, closeOf, rankedAnswer } from './madePicture'
import { DAY, NAME, SESSION, canvas, fresh, marksApart, painted, pathEnds, shown, sizes, wordsPainted } from './shownChart'

vi.mock('lightweight-charts', async () => (await import('../replay/lightweightCharts')).fakeCharts())

describe('the size, the place and the parts of a chart of What if', () => {
  beforeEach(fresh)

  afterEach(() => {
    document.documentElement.style.fontSize = ''
    vi.restoreAllMocks()
  })

  const fit = () => screen.getByRole('button', { name: 'Fit' })
  const isFitted = () => fit().getAttribute('aria-pressed') === 'true'
  const drag = (to: { clientX: number; clientY: number }) => {
    fireEvent.pointerDown(canvas(), { clientX: 10, clientY: 10, buttons: 1 })
    fireEvent.pointerMove(canvas(), { ...to, buttons: 1 })
  }

  it('is fitted from the start, the whole day with every price, and again with every picture', () => {
    const { again } = shown()
    const chart = chartOf(NAME)
    expect(isFitted()).toBe(true)
    expect(chart.scale.setVisibleLogicalRange).toHaveBeenLastCalledWith({ from: 0, to: chart.times().length - 1 })
    chart.priceScale('right').applyOptions({ autoScale: false })
    const framed = chart.scale.setVisibleLogicalRange.mock.calls.length
    again({}, answer({ version: 8 }))
    expect(chart.scale.setVisibleLogicalRange.mock.calls.length).toBeGreaterThan(framed)
    expect(chart.autoScaled()).toBe(true)
  })

  it.each([
    ['a drag along the day', { clientX: 90, clientY: 10 }],
    ['a pull on the price scale', { clientX: 10, clientY: 60 }],
  ])('is no longer after %s, and stays where the hand has put it until Fit is pressed', async (_, to) => {
    const { again } = shown()
    const range = chartOf(NAME).scale.setVisibleLogicalRange
    drag(to)
    expect(isFitted()).toBe(false)
    const framed = range.mock.calls.length
    again({ position: closeOf(4) }, answer({ version: 8 }))
    expect(range.mock.calls.length).toBe(framed)
    await userEvent.click(fit())
    expect(isFitted()).toBe(true)
    expect(range.mock.calls.length).toBeGreaterThan(framed)
  })

  it('is fitted once more by a press while it is fitted, and never let go by one', async () => {
    shown()
    const range = chartOf(NAME).scale.setVisibleLogicalRange
    const framed = range.mock.calls.length
    await userEvent.click(fit())
    expect([isFitted(), range.mock.calls.length > framed]).toEqual([true, true])
  })

  it('is made again as a line with the same price, paths and pointer, and lets go of everything when it is taken away', () => {
    const { again, point, listeners, unmount } = shown()
    again({ look: { width: 60, style: 'line' } }, answer())
    expect(shownCharts()).toHaveLength(1)
    expect(chartOf(NAME).data().map(({ value }) => value)).toEqual([100.01, 100.02, 100.03])
    expect(pathEnds()).toHaveLength(3)
    point(closeOf(3))
    expect(screen.getByText('100.03')).toBeVisible()
    unmount()
    expect([shownCharts().length, listeners.size]).toEqual([0, 0])
  })

  it('merges wider bars and stands the pointer on the bar that holds the minute', () => {
    const { point } = shown({ look: { width: 300, style: 'candles' }, position: closeOf(12) })
    expect(chartOf(NAME).data().map(({ close }) => close)).toEqual([100.05, 100.1, 100.12])
    point(closeOf(7))
    expect(chartOf(NAME).setCrosshairPosition).toHaveBeenLastCalledWith(100.1, chartTime(closeOf(5)), chartOf(NAME).series())
  })

  it('draws a per-second day by the second, the paths by the minute', () => {
    const seconds = Array.from({ length: 200 }, (_, at) => OPEN + (at + 1) * 1_000)
    const series: DaySeries = { ts: seconds, value: seconds.map((_, at) => at), strike: null }
    const session = { ...SESSION, source: undefined, grid: { first_ts: OPEN + 1_000, last_ts: closeOf(DAY), seconds: 22_500, gaps: [] } }
    const { point } = shown({ session, look: { width: 1, style: 'candles' }, position: closeOf(3) + 7_000 }, answer(), series)
    expect(chartOf(NAME).series().kind).toBe('line')
    expect(chartOf(NAME).data()).toHaveLength(187)
    point(closeOf(4))
    expect(chartOf(NAME).setCrosshairPosition).toHaveBeenLastCalledWith(100.1, chartTime(closeOf(3) + MINUTE), chartOf(NAME).series())
  })

  it('puts away what a switch puts away, and draws the whole real day from what it holds, asking nothing', () => {
    const fetched = vi.fn()
    vi.stubGlobal('fetch', fetched)
    const picture = answer()
    const { again, point } = shown({}, picture)
    const strokes = () => painted().filter((each) => each.kind === 'stroke').length
    const all = strokes()
    expect(wordsPainted()).toEqual([])
    again({}, picture, { switches: { ...FIRST_SWITCHES, outline: true } })
    expect(strokes()).toBe(all + 2)
    again({}, picture, { switches: { ...FIRST_SWITCHES, realDay: true } })
    expect(wordsPainted()).toEqual([])
    expect(strokes()).toBe(all)
    expect(chartOf(NAME).data()).toHaveLength(DAY)
    expect(chartOf(NAME).data().at(-1)?.close).toBe(103.75)
    point(closeOf(5))
    expect(screen.getByText('O 100.05 H 100.05 L 100.05 C 100.05')).toBeVisible()
    again({}, picture)
    expect(chartOf(NAME).data()).toHaveLength(3)
    expect(fetched).not.toHaveBeenCalled()
  })

  it('draws the ten closest paths until their switch is off, lifts the one that is pointed at and reads it', () => {
    const { again, point } = shown({}, rankedAnswer())
    const thin = () => painted().filter((each) => each.kind === 'stroke' && each.wide === 1.25).length
    expect(thin()).toBe(10)
    const [, second] = RANKED.closest
    fireEvent.pointerEnter(canvas())
    act(() => chartOf(NAME).point({ point: { x: 4, y: 30_000 - 102.2 }, time: chartTime(closeOf(4)) }))
    expect(lifted.now()).not.toBeNull()
    act(() => lifted.put(second.path))
    expect(thin()).toBe(9)
    point(closeOf(5))
    expect(screen.getByText(/Closest 2 102\.20$/)).toBeVisible()
    fireEvent.pointerLeave(canvas())
    expect(lifted.now()).toBeNull()
    expect(thin()).toBe(10)
    again({}, rankedAnswer(), { switches: { ...FIRST_SWITCHES, closest: false } })
    expect(thin()).toBe(0)
  })

  it('draws the closest paths no further than it is told, and reads them to their end', () => {
    const { again, point } = shown({}, rankedAnswer())
    const thin = () => painted().flatMap((each) => (each.kind === 'stroke' && each.wide === 1.25 ? [each.path.length] : []))
    expect(thin()).toEqual(Array(10).fill(3))
    again({}, rankedAnswer(), { closestUntil: closeOf(4) })
    expect(thin()).toEqual(Array(10).fill(2))
    const [, second] = RANKED.closest
    act(() => lifted.put(second.path))
    point(closeOf(5))
    expect(screen.getByText(/Closest 2 102\.20$/)).toBeVisible()
    act(() => lifted.put(null))
    again({}, rankedAnswer(), { closestUntil: closeOf(3) })
    expect(thin()).toEqual([])
    expect(pathEnds()).toHaveLength(3)
  })

  it('draws the named levels it is given, with no words', () => {
    const { again } = shown({}, answer())
    const strokes = () => painted().filter((each) => each.kind === 'stroke').length
    const without = strokes()
    again({}, answer(), { levels: [{ id: 'R1', words: 'R1', look: 'pivot', paise: 10_250 }] })
    expect(strokes()).toBe(without + 1)
    expect(wordsPainted()).toEqual([])
  })

  it('reads the close alone and keeps its price marks to four where it is small, and takes both back when it grows', () => {
    const { watching, to } = sizes()
    const { point, unmount } = shown()
    to(300, 180)
    expect(screen.getByText('100.03')).toBeVisible()
    expect(180 / ((marksApart() ?? 0) * 11)).toBeLessThanOrEqual(5)
    expect(marksApart()).toBeGreaterThan(2.5)
    to(900, 600)
    point(null)
    expect(screen.getByText('O 100.03 H 100.03 L 100.03 C 100.03')).toBeVisible()
    expect(marksApart()).toBe(2.5)
    unmount()
    expect(watching.size).toBe(0)
  })

  it('says nothing to the chart while a resize changes no size class', () => {
    const { to } = sizes()
    shown()
    to(900, 600)
    const told = chartOf(NAME).applyOptions.mock.calls.length
    to(880, 600)
    to(860, 610)
    expect(chartOf(NAME).applyOptions.mock.calls.length).toBe(told)
  })

  it('is drawn once a frame while it is resized: the drawing waits for the next frame, and the chart holds the day in view by itself', () => {
    const { to } = sizes()
    shown()
    const chart = chartOf(NAME)
    expect(chart.applyOptions).toHaveBeenCalledWith(expect.objectContaining({ autoSize: false }))
    to(700, 500)
    expect(chart.resize.mock.calls).toEqual([[700, 500]])
    const scales = chart.applyOptions.mock.calls.map(([options]) => (options as { timeScale?: object }).timeScale)
    expect(Object.assign({}, ...scales)).toMatchObject({ lockVisibleTimeRangeOnResize: true, allowShiftVisibleRangeOnWhitespaceReplacement: false })
    const asked = chart.scale.setVisibleLogicalRange.mock.calls.length
    act(() => chart.drawnAcross(700))
    expect(chart.scale.setVisibleLogicalRange.mock.calls.length).toBe(asked)
  })

  it('frames the day once it has a width, when it was made without one', () => {
    const { to } = sizes()
    shown()
    to(0, 0)
    const asked = chartOf(NAME).scale.setVisibleLogicalRange.mock.calls.length
    to(900, 600)
    expect(chartOf(NAME).scale.setVisibleLogicalRange.mock.calls.length).toBe(asked + 1)
  })

  it('keeps its place in time in another width and style, and is fitted again when it is opened anew', () => {
    const { again, unmount } = shown()
    drag({ clientX: 90, clientY: 10 })
    chartOf(NAME).scale.setVisibleLogicalRange({ from: 60, to: 120 })
    act(() => chartOf(NAME).zoomTo(null))
    again({ look: { width: 300, style: 'line' } }, answer())
    expect(chartOf(NAME).scale.setVisibleLogicalRange).toHaveBeenLastCalledWith({ from: 11.2, to: 23.2 })
    expect(isFitted()).toBe(false)
    again({ look: { width: 60, style: 'line' } }, answer())
    expect(chartOf(NAME).scale.setVisibleLogicalRange).toHaveBeenLastCalledWith({ from: 60, to: 120 })
    unmount()
    shown()
    expect(isFitted()).toBe(true)
  })

  it('opens its whole legend for the keyboard too', () => {
    shown()
    expect(canvas()).toHaveAttribute('tabindex', '0')
  })

  it('says that the price is being read, and when it could not be', async () => {
    let answer: (response: Response) => void = () => undefined
    vi.stubGlobal('fetch', vi.fn(() => new Promise<Response>((resolve) => (answer = resolve))))
    shown({}, null, null)
    expect(screen.getByText('Reading the day…')).toBeVisible()
    answer(new Response('{"error":{"code":"conflict","message":"the day is gone","details":{}}}', { status: 409 }))
    expect(await screen.findByRole('alert')).toHaveTextContent('the day is gone')
    expect(screen.queryByText('Reading the day…')).toBeNull()
  })
})
