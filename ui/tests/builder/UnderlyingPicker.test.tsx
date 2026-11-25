import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { UnderlyingPicker } from '../../src/builder/UnderlyingPicker'
import { untrustedText } from '../../src/builder/catalogue'
import { json, renderWithClient, serve } from '../pages/admin/serve'
import { CATALOGUE } from './catalogue'

function row(name: string) {
  const found = screen.getByRole('radio', { name }).closest('tr')
  if (!found) {
    throw new Error(`no row for ${name}`)
  }
  return found
}

describe('the underlying picker', () => {
  it('says one untrusted day in the singular', () => {
    expect(untrustedText(['2026-07-01'])).toBe('1 untrusted day, 2026-07-01 to 2026-07-01')
    expect(untrustedText(['2026-07-01', '2026-07-02'])).toBe('2 untrusted days, 2026-07-01 to 2026-07-02')
  })

  it("lists exactly the catalogue's underlyings in its order and disables one it cannot back, with its reasons", async () => {
    serve({ 'GET /api/v1/market/underlyings': json(CATALOGUE) })
    const chosen = vi.fn()
    renderWithClient(<UnderlyingPicker value="NIFTY" onChange={chosen} />)
    const radios = await screen.findAllByRole('radio')
    expect(radios.map((radio) => (radio as HTMLInputElement).value)).toEqual(['INDIAVIX', 'NIFTY', 'NIFTYNXT50', 'RELIANCE'])
    expect(radios.map((radio) => (radio as HTMLInputElement).disabled)).toEqual([true, false, true, false])
    expect(screen.getByRole('radio', { name: 'NIFTY' })).toBeChecked()
    const vix = screen.getByRole('list', { name: 'Why INDIAVIX cannot be backtested' })
    expect(within(vix).getAllByRole('listitem').map((item) => item.textContent)).toEqual([
      'INDIAVIX has no option, future or equity in the archive',
    ])
    const next = screen.getByRole('list', { name: 'Why NIFTYNXT50 cannot be backtested' })
    expect(within(next).getAllByRole('listitem').map((item) => item.textContent)).toEqual([
      'NIFTYNXT50 is in the archive, but no exchange is classified for it',
    ])
    expect(screen.queryByRole('list', { name: 'Why RELIANCE cannot be backtested' })).not.toBeInTheDocument()
    expect(screen.queryByRole('list', { name: 'Why NIFTY cannot be backtested' })).not.toBeInTheDocument()
    const nifty = within(row('NIFTY'))
    expect(nifty.getByText('index, NSE')).toBeInTheDocument()
    expect(nifty.getByText('options 2026-10-19 to 2026-10-28, 7 days, 7 trusted')).toBeInTheDocument()
    expect(nifty.getByText('spot 2026-10-19 to 2026-10-28, 7 days')).toBeInTheDocument()
    expect(within(row('NIFTYNXT50')).getByText('index, no exchange')).toBeInTheDocument()
    expect(within(row('RELIANCE')).getByText('futures 2026-10-28 to 2026-10-28, 1 day')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('radio', { name: 'INDIAVIX' }))
    expect(chosen).not.toHaveBeenCalled()
  })

  it('says which file a second spot comes from', async () => {
    const other = { instrument: 'spot' as const, source: 'INDICES_FnO', canonical: false, first_date: '2026-10-20', last_date: '2026-10-28', days: 6 }
    const nifty = CATALOGUE.underlyings[1]
    serve({
      'GET /api/v1/market/underlyings': json({ ...CATALOGUE, underlyings: [{ ...nifty, instruments: [...nifty.instruments, other] }] }),
    })
    renderWithClient(<UnderlyingPicker value="NIFTY" onChange={() => {}} />)
    expect(await screen.findByText('spot 2026-10-19 to 2026-10-28, 7 days')).toBeInTheDocument()
    expect(screen.getByText('spot in INDICES_FnO 2026-10-20 to 2026-10-28, 6 days')).toBeInTheDocument()
  })

  it('gives the name and the kind of what is chosen, a stock like an index', async () => {
    serve({ 'GET /api/v1/market/underlyings': json(CATALOGUE) })
    const chosen = vi.fn()
    renderWithClient(<UnderlyingPicker value="NIFTY" onChange={chosen} />)
    await userEvent.click(await screen.findByRole('radio', { name: 'RELIANCE' }))
    expect(chosen).toHaveBeenCalledWith('RELIANCE', 'stock')
  })

  it("shows an instrument's own reasons and the days whose axis is untrusted", async () => {
    const reason = { code: 'no_lot_size', instrument: 'futures', message: 'no index_future lot size of NIFTY applies to the contract expiring on 2026-11-25' }
    const futures = { instrument: 'futures' as const, source: 'INDICES_FnO', first_date: '2026-10-20', last_date: '2026-10-28', days: 6, backtestable: false, reasons: [reason] }
    const nifty = { ...CATALOGUE.underlyings[1], untrusted_days: ['2026-07-01', '2026-07-02', '2026-07-03'] }
    serve({
      'GET /api/v1/market/underlyings': json({
        ...CATALOGUE,
        underlyings: [{ ...nifty, instruments: [...nifty.instruments, futures] }],
      }),
    })
    renderWithClient(<UnderlyingPicker value="NIFTY" onChange={() => {}} />)
    expect(await screen.findByRole('list', { name: 'Why NIFTY cannot be backtested' })).toHaveTextContent(reason.message)
    expect(screen.getByRole('radio', { name: 'NIFTY' })).toBeEnabled()
    expect(screen.getByText('3 untrusted days, 2026-07-01 to 2026-07-03')).toBeInTheDocument()
  })

  it('finds an underlying in a long list, and names what is chosen wherever it has scrolled to', async () => {
    serve({ 'GET /api/v1/market/underlyings': json(CATALOGUE) })
    renderWithClient(<UnderlyingPicker value="NIFTY" onChange={() => {}} />)
    await screen.findAllByRole('radio')
    expect(screen.getByText('Chosen: NIFTY')).toBeInTheDocument()
    await userEvent.type(screen.getByLabelText('Find an underlying'), 'rel')
    expect(screen.getAllByRole('radio').map((radio) => (radio as HTMLInputElement).value)).toEqual(['RELIANCE'])
    expect(screen.getByText('Chosen: NIFTY')).toBeInTheDocument()
  })

  it('says why it cannot list anything when the catalogue is not built', async () => {
    serve({
      'GET /api/v1/market/underlyings': json({ error: { code: 'unconfigured', message: 'the catalogue is not built' } }, 422),
    })
    renderWithClient(<UnderlyingPicker value="NIFTY" onChange={() => {}} />)
    expect(await screen.findByRole('alert')).toHaveTextContent('the catalogue is not built')
  })
})
