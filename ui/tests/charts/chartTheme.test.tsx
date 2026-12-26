import { act, renderHook, waitFor } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { readChartTheme, useChartTheme } from '../../src/charts/chartTheme'
import { TOKEN_VALUES, chartColour, chooseTheme, themeSheet } from './themeSheet'

const SERIES = Array.from({ length: 8 }, (_, at) => `--chart-series-${at + 1}`)
const STEPS = Array.from({ length: 7 }, (_, at) => at + 1)

describe('the chart theme, read from the tokens by name', () => {
  let removeSheet: () => void

  beforeEach(() => {
    removeSheet = themeSheet()
    chooseTheme('light')
  })

  afterEach(() => {
    removeSheet()
    chooseTheme(null)
  })

  it('reads every colour and font a chart draws with from the tokens and the chart palette, at the time it is asked', () => {
    const light = readChartTheme()
    expect(light).toEqual({
      text: TOKEN_VALUES.light['--color-text'],
      soft: TOKEN_VALUES.light['--color-text-2'],
      muted: TOKEN_VALUES.light['--color-muted'],
      grid: TOKEN_VALUES.light['--color-border'],
      axis: TOKEN_VALUES.light['--color-border-strong'],
      surface: TOKEN_VALUES.light['--color-surface'],
      accent: TOKEN_VALUES.light['--color-accent'],
      gain: chartColour('--chart-gain', 'light'),
      loss: chartColour('--chart-loss', 'light'),
      lossTint: TOKEN_VALUES.light['--color-loss-tint'],
      series: SERIES.map((name) => chartColour(name, 'light')),
      closest: Array.from({ length: 10 }, (_, at) => chartColour(`--chart-closest-${at + 1}`, 'light')),
      sequential: STEPS.map((step) => chartColour(`--chart-sequential-${step}`, 'light')),
      diverging: STEPS.map((step) => chartColour(`--chart-diverging-${step}`, 'light')),
      body: TOKEN_VALUES.light['--font-body'],
      mono: TOKEN_VALUES.light['--font-mono'],
    })
    chooseTheme('dark')
    expect(readChartTheme().series[0]).toBe(chartColour('--chart-series-1', 'dark'))
    expect(readChartTheme().surface).toBe(TOKEN_VALUES.dark['--color-surface'])
  })

  it('gives every chart the other theme when the theme switches, and the same theme while nothing changes', async () => {
    const { result, rerender } = renderHook(() => useChartTheme())
    const light = result.current
    rerender()
    expect(result.current).toBe(light)
    act(() => chooseTheme('dark'))
    await waitFor(() => expect(result.current.series[0]).toBe(chartColour('--chart-series-1', 'dark')))
    expect(result.current.text).toBe(TOKEN_VALUES.dark['--color-text'])
    expect(result.current.diverging[0]).toBe(chartColour('--chart-diverging-1', 'dark'))
    expect(light.series[0]).toBe(chartColour('--chart-series-1', 'light'))
  })

  it('keeps the same theme when the page changes an attribute that moves no colour', async () => {
    const { result } = renderHook(() => useChartTheme())
    const before = result.current
    act(() => document.documentElement.setAttribute('lang', 'en-IN'))
    await act(() => Promise.resolve())
    expect(result.current).toBe(before)
    document.documentElement.removeAttribute('lang')
  })

  it("follows the system's setting when the theme is left to it", async () => {
    const listeners: (() => void)[] = []
    vi.stubGlobal('matchMedia', () => ({ matches: false, addEventListener: (_: string, on: () => void) => listeners.push(on), removeEventListener: vi.fn() }))
    chooseTheme(null)
    const { result } = renderHook(() => useChartTheme())
    expect(result.current.series[0]).toBe(chartColour('--chart-series-1', 'light'))
    const system = document.createElement('style')
    system.textContent = `:root:not([data-theme='light']) { --chart-series-1: ${chartColour('--chart-series-1', 'dark')}; }`
    document.head.append(system)
    act(() => listeners.forEach((on) => on()))
    expect(listeners.length).toBeGreaterThan(0)
    expect(result.current.series[0]).toBe(chartColour('--chart-series-1', 'dark'))
    system.remove()
  })
})
