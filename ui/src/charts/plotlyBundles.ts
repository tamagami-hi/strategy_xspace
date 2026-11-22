export interface Plotly {
  react(node: HTMLElement, data: unknown[], layout: object, config: object): Promise<unknown>
  purge(node: HTMLElement): void
}

interface Bundle {
  traces: ReadonlySet<string> | null
  load: () => Promise<{ default: Plotly }>
}

const CARTESIAN: Bundle = {
  traces: new Set([
    'bar',
    'box',
    'contour',
    'heatmap',
    'histogram',
    'histogram2d',
    'histogram2dcontour',
    'image',
    'pie',
    'scatter',
    'scatterternary',
    'violin',
  ]),
  load: () => import('plotly.js-cartesian-dist-min'),
}

const FINANCE: Bundle = {
  traces: new Set(['bar', 'candlestick', 'funnel', 'funnelarea', 'histogram', 'indicator', 'ohlc', 'pie', 'scatter', 'waterfall']),
  load: () => import('plotly.js-finance-dist-min'),
}

const GL2D: Bundle = {
  traces: new Set(['parcoords', 'scatter', 'scattergl', 'splom']),
  load: () => import('plotly.js-gl2d-dist-min'),
}

const EVERY_TRACE: Bundle = { traces: null, load: () => import('plotly.js-dist-min') }

const PARTIAL = [CARTESIAN, FINANCE, GL2D]
const DEFAULT_TRACE = 'scatter'
const IDLE_WITHIN_MS = 2_000

const loading = new Map<Bundle, Promise<Plotly>>()

function loaded(bundle: Bundle) {
  const known = loading.get(bundle)
  if (known) {
    return known
  }
  const started = bundle.load().then(
    (module) => module.default,
    (failure: unknown) => {
      loading.delete(bundle)
      throw failure
    },
  )
  loading.set(bundle, started)
  return started
}

export function traceTypes(data: readonly unknown[]): string[] {
  return data.map((trace) => {
    const type = typeof trace === 'object' && trace !== null ? (trace as { type?: unknown }).type : undefined
    return typeof type === 'string' ? type : DEFAULT_TRACE
  })
}

function bundleFor(data: readonly unknown[]) {
  const types = traceTypes(data)
  return PARTIAL.find((bundle) => types.every((type) => bundle.traces?.has(type))) ?? EVERY_TRACE
}

export function plotlyFor(data: readonly unknown[]): Promise<Plotly> {
  return loaded(bundleFor(data))
}

function idle() {
  return new Promise<void>((resolve) => {
    if (typeof window.requestIdleCallback === 'function') {
      window.requestIdleCallback(() => resolve(), { timeout: IDLE_WITHIN_MS })
    } else {
      setTimeout(resolve, IDLE_WITHIN_MS)
    }
  })
}

export async function preloadPlotly(): Promise<void> {
  for (const bundle of PARTIAL) {
    await idle()
    await loaded(bundle)
  }
}
