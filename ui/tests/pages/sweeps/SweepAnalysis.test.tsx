import type { QueryClient } from '@tanstack/react-query'
import { screen, waitFor, within } from '@testing-library/react'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import { json } from '../admin/serve'
import { renderAt } from '../../support/routed'
import { PATH, routes } from './sweepRoutes'
import { openTab } from './tabs'

const plotly = vi.hoisted(() => ({ react: vi.fn(), purge: vi.fn() }))
vi.mock('../../../src/charts/plotlyBundles', () => ({ plotlyFor: () => Promise.resolve(plotly), preloadPlotly: () => Promise.resolve() }))

function pollOf(client: QueryClient, id: string) {
  const query = client.getQueryCache().find({ queryKey: ['analyses', id] })
  const poll = query?.observers[0]?.options.refetchInterval
  return typeof poll === 'function' && query ? poll(query as never) : poll
}

describe("the sweep's analysis", () => {
  const ANALYSIS = 'GET /api/v1/analyses/a1'

  beforeEach(() => {
    plotly.react.mockClear()
  })

  it('says analysis queued, and when it starts, until it is done', async () => {
    renderAt(PATH, {
      ...routes({ analysis_id: 'a1' }),
      [ANALYSIS]: json({ status: 'queued', starts_after_ts: Date.UTC(2026, 9, 30, 10, 10), summary: null, figures: [], tables: [] }),
    })
    await openTab('Analysis')
    expect(await screen.findByText('analysis queued, starts after 15:40')).toBeInTheDocument()
  })

  it('promises no analysis to a finished sweep that has none', async () => {
    renderAt(PATH, routes())
    await openTab('Analysis')
    const section = await screen.findByRole('region', { name: 'The analysis' })
    expect(within(section).getByText('This sweep has no analysis.')).toBeInTheDocument()
  })

  it('says the analysis comes after a sweep still working', async () => {
    renderAt(PATH, routes({ status: 'running', trials_done: 2, best_trial: null }))
    await openTab('Analysis')
    const section = await screen.findByRole('region', { name: 'The analysis' })
    expect(within(section).getByText('The analysis comes when the sweep is done.')).toBeInTheDocument()
    expect(section).not.toHaveTextContent('analysis queued')
  })

  it.each(['failed', 'cancelled'])('says a %s sweep did not finish, and promises no analysis', async (status) => {
    renderAt(PATH, routes({ status, best_trial: null }))
    await openTab('Analysis')
    const section = await screen.findByRole('region', { name: 'The analysis' })
    expect(within(section).getByText('This sweep did not finish, so it has no analysis.')).toBeInTheDocument()
    expect(section).not.toHaveTextContent('analysis queued')
  })

  it('says a cancelled analysis was cancelled, whatever an earlier try left, and stops reading it', async () => {
    const { client } = renderAt(PATH, {
      ...routes({ analysis_id: 'a1' }),
      [ANALYSIS]: json({ status: 'cancelled', starts_after_ts: null, summary: { error: 'an earlier failure' }, figures: [], tables: [] }),
    })
    await openTab('Analysis')
    const section = await screen.findByRole('region', { name: 'The analysis' })
    expect(await within(section).findByRole('alert')).toHaveTextContent('The analysis was cancelled')
    expect(section).not.toHaveTextContent('analysis queued')
    expect(pollOf(client, 'a1')).toBe(false)
  })

  it.each(['claimed', 'running'])('says a %s analysis is running, and keeps reading it', async (status) => {
    const { client } = renderAt(PATH, {
      ...routes({ analysis_id: 'a1' }),
      [ANALYSIS]: json({ status, starts_after_ts: null, summary: null, figures: [], tables: [] }),
    })
    await openTab('Analysis')
    expect(await screen.findByText('analysis running')).toBeInTheDocument()
    expect(pollOf(client, 'a1')).toBeGreaterThan(0)
  })

  it('draws each figure the worker returned, and names what failed in a partial report', async () => {
    const figure = { data: [{ type: 'bar', x: [1], y: [2] }], layout: { title: { text: 'PBO' } } }
    renderAt(PATH, {
      ...routes({ analysis_id: 'a1', parameters: { sl_pct: [15, 20] } }),
      [ANALYSIS]: json({
        status: 'done',
        starts_after_ts: null,
        summary: { status: 'partial', failed: ['cscv'], tables: 1, figures: 1 },
        figures: ['pbo'],
        tables: [],
      }),
      [`${ANALYSIS}/figures/pbo`]: json(figure),
    })
    await openTab('Analysis')
    expect(await screen.findByRole('img', { name: 'pbo' })).toBeInTheDocument()
    await waitFor(() => expect(plotly.react).toHaveBeenCalled())
    expect(plotly.react.mock.calls[0][1]).toEqual(figure.data)
    expect(screen.getByText('A partial report: cscv failed')).toBeInTheDocument()
  })

  it("groups the worker's figures under readable headings, and opens the whole analysis", async () => {
    const figures = ['sweep_heatmap_entry_time_sl_pct', 'pbo_scatter', 'sweep_stability_sl_pct', 'pbo']
    const figure = { data: [{ type: 'bar', x: [1], y: [2] }] }
    renderAt(PATH, {
      ...routes({ analysis_id: 'a1' }),
      [ANALYSIS]: json({ status: 'done', starts_after_ts: null, summary: null, figures, tables: [] }),
      ...Object.fromEntries(figures.map((name) => [`${ANALYSIS}/figures/${name}`, json(figure)])),
    })
    await openTab('Analysis')
    const section = await screen.findByRole('region', { name: 'The analysis' })
    expect(within(section).getByRole('link', { name: 'Open this analysis' })).toHaveAttribute('href', '/analyses/a1')
    const groups = within(section).getAllByRole('region').map((each) => each.getAttribute('aria-label'))
    expect(groups).toEqual(['Overfitting', 'Around the best trial', 'Parameter pairs', 'Other figures'])
    const pairs = within(section).getByRole('region', { name: 'Parameter pairs' })
    expect(within(pairs).getByRole('heading', { name: 'entry_time and sl_pct' })).toBeInTheDocument()
    expect(await within(pairs).findByRole('img', { name: 'entry_time and sl_pct' })).toBeInTheDocument()
    expect(within(section).getByRole('heading', { name: 'The chosen trial in and out of sample' })).toBeInTheDocument()
    expect(within(section).getByRole('heading', { name: 'sl_pct around the best trial' })).toBeInTheDocument()
  })

  it('says when the analysis failed', async () => {
    renderAt(PATH, {
      ...routes({ analysis_id: 'a1' }),
      [ANALYSIS]: json({ status: 'failed', starts_after_ts: null, summary: null, figures: [], tables: [] }),
    })
    await openTab('Analysis')
    expect(await screen.findByText('The analysis failed')).toBeInTheDocument()
  })

  it('shows why a figure or the analysis could not be read', async () => {
    renderAt(PATH, { ...routes({ analysis_id: 'gone', parameters: { sl_pct: [15, 20] } }) })
    await openTab('Analysis')
    expect(await screen.findByRole('alert')).toHaveTextContent('not found')
  })
})
