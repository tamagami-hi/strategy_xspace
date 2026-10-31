import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { OPTIONS_ONLY, UnderlyingPicker } from '../../src/builder/UnderlyingPicker'
import { json, renderWithClient, serve } from '../pages/admin/serve'
import { CATALOGUE } from './catalogue'

describe('the underlying picker', () => {
  it("lists exactly the catalogue's underlyings in its order and disables one it cannot back, with its reasons", async () => {
    serve({ 'GET /api/v1/market/underlyings': json(CATALOGUE) })
    const chosen = vi.fn()
    renderWithClient(<UnderlyingPicker value="NIFTY" onChange={chosen} />)
    const radios = await screen.findAllByRole('radio')
    expect(radios.map((radio) => (radio as HTMLInputElement).value)).toEqual(['INDIAVIX', 'NIFTY', 'NIFTYNXT50', 'RELIANCE'])
    expect(radios.map((radio) => (radio as HTMLInputElement).disabled)).toEqual([true, false, true, true])
    expect(screen.getByRole('radio', { name: 'NIFTY' })).toBeChecked()
    const vix = screen.getByRole('list', { name: 'Why INDIAVIX cannot be backtested' })
    expect(within(vix).getAllByRole('listitem').map((item) => item.textContent)).toEqual([
      'INDIAVIX has no option, future or equity in the archive',
    ])
    const next = screen.getByRole('list', { name: 'Why NIFTYNXT50 cannot be backtested' })
    expect(within(next).getAllByRole('listitem').map((item) => item.textContent)).toEqual([
      'NIFTYNXT50 is in the archive, but no exchange is classified for it',
    ])
    expect(screen.getByRole('list', { name: 'Why RELIANCE cannot be backtested' })).toHaveTextContent(OPTIONS_ONLY)
    expect(screen.queryByRole('list', { name: 'Why NIFTY cannot be backtested' })).not.toBeInTheDocument()
    expect(screen.getByText('index, NSE, options 2026-10-19 to 2026-10-28, 7 days, 7 trusted')).toBeInTheDocument()
    expect(screen.getByText('index, no exchange, options 2026-10-19 to 2026-10-28, 7 days, 7 trusted')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('radio', { name: 'INDIAVIX' }))
    expect(chosen).not.toHaveBeenCalled()
  })

  it('says why it cannot list anything when the catalogue is not built', async () => {
    serve({
      'GET /api/v1/market/underlyings': json({ error: { code: 'unconfigured', message: 'the catalogue is not built' } }, 422),
    })
    renderWithClient(<UnderlyingPicker value="NIFTY" onChange={() => {}} />)
    expect(await screen.findByRole('alert')).toHaveTextContent('the catalogue is not built')
  })
})
