import { fireEvent, screen } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { chartTime } from '../../src/charts/chartTime'
import type { ChartSource } from '../../src/replay/charts/source'
import { chartOf } from '../replay/lightweightCharts'
import { SPOT_ANSWER, answer, closeOf, spotWith } from './madePicture'
import { DAY, NAME, SESSION, canvas, clouds, enter, fresh, painted, pathEnds, pointAt, shown } from './shownChart'

vi.mock('lightweight-charts', async () => (await import('../replay/lightweightCharts')).fakeCharts())

describe('a chart of What if', () => {
  beforeEach(fresh)

  afterEach(() => {
    document.documentElement.style.fontSize = ''
    vi.restoreAllMocks()
  })

  it('draws the real price up to the replay and frames the whole day, with room after the close for the names', () => {
    shown()
    const chart = chartOf(NAME)
    expect(chart.data().map(({ time, close }) => [time, close])).toEqual([1, 2, 3].map((minute) => [chartTime(closeOf(minute - 1)), 100 + minute / 100]))
    expect(chart.times().length).toBeGreaterThan(DAY)
    expect(chart.scale.setVisibleLogicalRange).toHaveBeenLastCalledWith({ from: 0, to: chart.times().length - 1 })
  })

  it('draws the paths of its own part of the picture, and leaves them out when no picture is there', () => {
    const { again } = shown()
    expect(pathEnds()).toEqual([97.2, 100.3, 103.1])
    again({}, null)
    expect(pathEnds()).toEqual([])
    again({ source: { kind: 'pe', strike: 2_500_000 } }, answer())
    expect(pathEnds()).toEqual([54.5, 50.5, 47.9, 52])
  })

  it('makes no new cloud while the price moves on, and one for the next picture', () => {
    const picture = answer()
    const { again } = shown({}, picture)
    painted()
    again({ position: closeOf(4) }, picture)
    painted()
    expect(chartOf(NAME).data()).toHaveLength(4)
    expect(clouds()).toHaveLength(1)
    again({ position: closeOf(4) }, spotWith({ grid: { ...SPOT_ANSWER.grid, counts: [[0, 8, 0, 0], [1, 7, 0, 0], [2, 6, 0, 0]] } }))
    painted()
    expect(clouds()).toHaveLength(2)
  })

  it('says nothing of paths that are not judged, and of a failed test that it is not passed', () => {
    const { again } = shown()
    expect(screen.queryByText(/not tested yet/i)).toBeNull()
    again({}, answer(), { trusted: false })
    expect(screen.getByText('Test not passed')).toBeVisible()
    again({}, answer(), { trusted: true })
    expect(screen.queryByText('Test not passed')).toBeNull()
  })

  it('says beside its paths what was laid beside the rule, and not where nothing is drawn', () => {
    const { again } = shown()
    again({}, answer(), { laid: ['a made-up sentence'] })
    expect(screen.getByText('a made-up sentence')).toBeVisible()
    again({ source: { kind: 'vix' } }, answer(), { laid: ['a made-up sentence'] })
    expect(screen.queryByText('a made-up sentence')).toBeNull()
  })

  it('of a running day says that it is live, and of an ended one that it is a snapshot', () => {
    const live = { ...SESSION, source: undefined, live: { snapshot: false, what_if: null } }
    const { again } = shown({ session: live })
    expect(screen.getByText('Live')).toBeVisible()
    again({ session: live }, null)
    expect(screen.queryByText('Live')).toBeNull()
    again({ session: { ...live, live: { snapshot: true, what_if: null } } }, answer())
    expect(screen.queryByText('Live')).toBeNull()
    expect(screen.getByText('Snapshot of 2026-08-12')).toBeVisible()
    again({ session: SESSION }, answer())
    expect(screen.queryByText(/Live|Snapshot/)).toBeNull()
  })

  it('says why no path is drawn, the real price going on', () => {
    const vix: ChartSource = { kind: 'vix' }
    const { again } = shown({ source: vix })
    expect(screen.getByText(/^No path is drawn for a volatility/)).toBeVisible()
    expect(chartOf(NAME).data()).toHaveLength(3)
    again({ source: { kind: 'spot' } }, spotWith({ missing: { edges: 'no_smile' } }))
    expect(screen.getByText('No option around the index traded at this minute, so nothing is drawn.')).toBeVisible()
    expect(chartOf(NAME).data()).toHaveLength(3)
  })

  it('reads the newest bar, and the paths at the minute the pointer of another chart stands on, with its own crosshair there', () => {
    const { point } = shown()
    expect(screen.getByText('O 100.03 H 100.03 L 100.03 C 100.03')).toBeVisible()
    point(closeOf(5))
    expect(screen.getByText('09:20')).toBeVisible()
    expect(screen.getByText('Edges 97.00 to 103.00 90 of 100 paths 97.80 to 102.20 Half of the paths 99.10 to 100.80 Middle 100.20 Upper extreme 103.10 Normal 100.30 Lower extreme 97.20')).toBeVisible()
    expect(chartOf(NAME).setCrosshairPosition).toHaveBeenLastCalledWith(100.2, chartTime(closeOf(4)), chartOf(NAME).series())
    point(null)
    expect(chartOf(NAME).clearCrosshairPosition).toHaveBeenCalledOnce()
    expect(screen.getByText('09:18')).toBeVisible()
  })

  it('follows the pointer without rendering React once', () => {
    const { point, onRender } = shown()
    enter()
    const before = onRender.mock.calls.length
    for (let minute = 1; minute <= DAY; minute += 1) {
      point(closeOf(minute))
      pointAt(minute)
    }
    expect(screen.getByText('15:30')).toBeVisible()
    expect(onRender.mock.calls.length).toBe(before)
    expect(before).toBeGreaterThan(0)
  })

  it('sends on the minute its own pointer stands on, by its end and once a minute, and nothing after the close', () => {
    const { onPointer } = shown()
    enter()
    pointAt(2)
    pointAt(2)
    pointAt(3)
    chartOf(NAME).point({ point: { x: 10, y: 20 }, time: chartTime(closeOf(DAY + 3)) })
    expect(onPointer.mock.calls).toEqual([[closeOf(2)], [closeOf(3)], [null]])
  })

  it('never sends on a crosshair that code has put there, so the charts do not chase each other', () => {
    const { onPointer, point } = shown()
    pointAt(2)
    point(closeOf(4))
    pointAt(4)
    expect(onPointer).not.toHaveBeenCalled()
    enter()
    pointAt(4)
    expect(onPointer).toHaveBeenCalledExactlyOnceWith(closeOf(4))
  })

  it('leaves its crosshair to the pointer that is over it, and takes the shared one away when the pointer leaves', () => {
    const { onPointer, point } = shown()
    enter()
    pointAt(2)
    point(closeOf(2))
    expect(chartOf(NAME).setCrosshairPosition).not.toHaveBeenCalled()
    fireEvent.pointerLeave(canvas())
    expect(onPointer).toHaveBeenLastCalledWith(null)
    point(closeOf(2))
    expect(chartOf(NAME).setCrosshairPosition).toHaveBeenCalledOnce()
  })

  it('writes the minute it sends beside the pointer, not the start of the bar', () => {
    shown()
    const applied = chartOf(NAME).applyOptions.mock.calls.map(([options]) => options as { localization?: { timeFormatter: (time: number) => string } })
    const { timeFormatter } = applied.find(({ localization }) => localization !== undefined)?.localization ?? {}
    expect(timeFormatter?.(chartTime(closeOf(29)))).toBe('09:45')
  })

  it('writes the hours of the day under it, and none over the empty places after the close', () => {
    shown()
    const applied = chartOf(NAME).applyOptions.mock.calls.map(([options]) => options as { timeScale?: { tickMarkFormatter?: (time: number, type: number) => string } })
    const { tickMarkFormatter } = applied.find(({ timeScale }) => timeScale?.tickMarkFormatter !== undefined)?.timeScale ?? {}
    expect(tickMarkFormatter?.(chartTime(closeOf(45)), 3)).toBe('10:00')
    expect(tickMarkFormatter?.(chartTime(closeOf(45) + 5_000), 4)).toBe('10:00:05')
    expect(tickMarkFormatter?.(chartTime(closeOf(DAY + 30)), 3)).toBe('')
  })

  it('lets the wheel and a finger scroll the long page instead of the chart', () => {
    shown()
    const applied = Object.assign({}, ...chartOf(NAME).applyOptions.mock.calls.map(([options]) => options)) as { handleScroll?: object; handleScale?: object }
    expect(applied.handleScroll).toMatchObject({ mouseWheel: false, vertTouchDrag: false })
    expect(applied.handleScale).toMatchObject({ mouseWheel: false })
  })
})
