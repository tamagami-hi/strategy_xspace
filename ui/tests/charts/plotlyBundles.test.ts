import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'

const bundles = vi.hoisted(() => {
  const fake = (name: string) => ({ name, react: vi.fn(), purge: vi.fn() })
  return { cartesian: fake('cartesian'), finance: fake('finance'), gl2d: fake('gl2d'), every: fake('every'), loads: [] as string[] }
})

const loadedAs = vi.hoisted(() => (key: 'cartesian' | 'finance' | 'gl2d' | 'every') => ({
  get default() {
    bundles.loads.push(key)
    return bundles[key]
  },
}))

vi.mock('plotly.js-cartesian-dist-min', () => loadedAs('cartesian'))
vi.mock('plotly.js-finance-dist-min', () => loadedAs('finance'))
vi.mock('plotly.js-gl2d-dist-min', () => loadedAs('gl2d'))
vi.mock('plotly.js-dist-min', () => loadedAs('every'))

const IDLE_WITHIN_MS = 2_000

async function fresh() {
  vi.resetModules()
  bundles.loads.length = 0
  return import('../../src/charts/plotlyBundles')
}

async function drawerOf(data: unknown[]) {
  const { plotlyFor } = await fresh()
  return ((await plotlyFor(data)) as unknown as { name: string }).name
}

describe('the Plotly bundle a figure is drawn with', () => {
  it('draws the scatter, bar, histogram and heatmap traces the app and the worker draw with the cartesian bundle', async () => {
    expect(await drawerOf([{ type: 'heatmap' }, { type: 'scatter' }])).toBe('cartesian')
    expect(await drawerOf([{ type: 'histogram' }])).toBe('cartesian')
    expect(await drawerOf([{ type: 'bar' }, { type: 'bar' }])).toBe('cartesian')
  })

  it('reads a trace with no type as a scatter, as Plotly does', async () => {
    const { traceTypes } = await fresh()
    expect(traceTypes([{ y: [1] }, null, 'line', { type: 7 }])).toEqual(['scatter', 'scatter', 'scatter', 'scatter'])
    expect(await drawerOf([{ x: [1], y: [2] }])).toBe('cartesian')
  })

  it("draws the worker's waterfall with the finance bundle and its scattergl with the gl2d bundle", async () => {
    expect(await drawerOf([{ type: 'waterfall' }])).toBe('finance')
    expect(await drawerOf([{ type: 'waterfall' }, { type: 'scatter' }])).toBe('finance')
    expect(await drawerOf([{ type: 'scattergl' }])).toBe('gl2d')
  })

  it('draws traces no one partial bundle holds together, or a type none holds, with the full bundle', async () => {
    expect(await drawerOf([{ type: 'heatmap' }, { type: 'waterfall' }])).toBe('every')
    expect(await drawerOf([{ type: 'scatter3d' }])).toBe('every')
  })

  it('loads each bundle once, however many figures ask for it', async () => {
    const { plotlyFor } = await fresh()
    await Promise.all([plotlyFor([{ type: 'bar' }]), plotlyFor([{ type: 'heatmap' }]), plotlyFor([{ type: 'histogram' }])])
    await plotlyFor([{ type: 'scatter' }])
    expect(bundles.loads).toEqual(['cartesian'])
  })
})

describe('the Plotly bundles loaded ahead, while the browser is idle', () => {
  const waiting: (() => void)[] = []

  beforeEach(() => {
    waiting.length = 0
  })

  afterEach(() => {
    vi.useRealTimers()
  })

  async function nextIdle() {
    waiting.shift()?.()
    await vi.waitFor(() => expect(waiting.length > 0 || bundles.loads.length === 3).toBe(true))
  }

  it('loads the cartesian, finance and gl2d bundles in turn, each when the browser is next idle', async () => {
    vi.stubGlobal('requestIdleCallback', (call: () => void) => waiting.push(call))
    const { preloadPlotly } = await fresh()
    const done = preloadPlotly()
    expect(bundles.loads).toEqual([])
    expect(waiting).toHaveLength(1)
    await nextIdle()
    expect(bundles.loads).toEqual(['cartesian'])
    await nextIdle()
    expect(bundles.loads).toEqual(['cartesian', 'finance'])
    await nextIdle()
    await done
    expect(bundles.loads).toEqual(['cartesian', 'finance', 'gl2d'])
  })

  it('waits on a timer where the browser has no idle callback', async () => {
    vi.stubGlobal('requestIdleCallback', undefined)
    vi.useFakeTimers({ toFake: ['setTimeout'] })
    const { preloadPlotly } = await fresh()
    const done = preloadPlotly()
    await vi.advanceTimersByTimeAsync(IDLE_WITHIN_MS - 1)
    expect(bundles.loads).toEqual([])
    await vi.runAllTimersAsync()
    await done
    expect(bundles.loads).toEqual(['cartesian', 'finance', 'gl2d'])
  })
})

describe('a Plotly bundle that fails to load', () => {
  afterEach(() => {
    vi.doUnmock('plotly.js-gl2d-dist-min')
  })

  it('is loaded again the next time a figure asks for it', async () => {
    const { plotlyFor } = await fresh()
    vi.doMock('plotly.js-gl2d-dist-min', () => {
      throw new Error('the chunk did not arrive')
    })
    await expect(plotlyFor([{ type: 'scattergl' }])).rejects.toThrow()
    vi.doMock('plotly.js-gl2d-dist-min', () => ({ default: bundles.gl2d }))
    expect(await plotlyFor([{ type: 'scattergl' }])).toBe(bundles.gl2d)
  })
})
