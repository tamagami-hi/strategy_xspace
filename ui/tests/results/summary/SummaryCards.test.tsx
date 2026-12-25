import { waitFor, within } from '@testing-library/react'
import { describe, expect, it, vi } from 'vitest'
import { json } from '../../pages/admin/serve'
import { RUN } from '../serveRun'
import { EVERY, FIRST, LOST, SECOND, UNPRICED, opened, page, row, texts } from './serveSummary'

vi.mock('lightweight-charts', async () => (await import('../plotting')).fakeCharts())
vi.mock('../../../src/charts/PlotlyFigure', async () => (await import('../plotting')).fakeFigure())

describe('the best and the worst trades when some are unknown', () => {
  it('ranks the known ones and says how many are left out and why', async () => {
    const unknown = { parts: ['brokerage'], trades: 1 }
    const { panel } = await opened({ [EVERY]: page([LOST, UNPRICED, SECOND, FIRST], { unknown }) })
    const card = within(panel.getByRole('region', { name: 'Best and worst trades' }))
    expect(await card.findByText('1 trade is left out, its net profit unknown: brokerage unknown.')).toBeInTheDocument()
    expect(card.getAllByRole('row')).toHaveLength(4)
  })

  it('says no expiry of a share beside options', async () => {
    const share = { ...SECOND, dte: null, legs: [{ ...SECOND.legs[0], expiry: null }] }
    const { panel } = await opened({ [EVERY]: page([LOST, share, { ...FIRST, dte: null }]) })
    const table = panel.getByRole('table', { name: 'Best and worst trades' })
    await waitFor(() => expect(texts(table).map(([, traded]) => traded)).toEqual(['Traded on', 'unknown', 'no expiry', 'Day before expiry']))
  })

  it('says that there is no trade, with no table', async () => {
    const { panel } = await opened({ [EVERY]: page([]) }, { trades: { value: 0, n: 0, unit: 'count' } })
    const card = within(panel.getByRole('region', { name: 'Best and worst trades' }))
    expect(await card.findByText('This view has no trade.')).toBeInTheDocument()
    expect(card.queryByRole('table')).not.toBeInTheDocument()
  })
})

describe('the days to expiry beyond the first rows', () => {
  it.each([
    [8, 'The other row is in When it works.'],
    [10, 'The other 3 are in When it works.'],
  ])('of %i rows says %s', async (count, said) => {
    const rows = Array.from({ length: count }, (_, at) => row(String(at), 5, 100, 0.5))
    const { panel } = await opened({
      [`GET ${RUN}/breakdown?adjustment=base&by=dte&count=positions`]: json({ by: 'dte', trades_counted: 'positions', rows }),
    })
    expect(await panel.findByText(said)).toBeInTheDocument()
  })
})
