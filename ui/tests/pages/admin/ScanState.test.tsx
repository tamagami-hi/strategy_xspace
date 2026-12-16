import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { renderAt } from '../../support/routed'
import { AT, MARKET, overview } from './marketFixture'
import { changes, confirmChange, json } from './serve'

const SCAN = '/api/v1/admin/market/market-scan'

function panel() {
  return screen.findByRole('group', { name: 'Market scan' })
}

function rows(scan: HTMLElement) {
  const table = within(scan).getByRole('table', { name: 'Source-days scanned' })
  return within(table)
    .getAllByRole('row')
    .map((row) => Array.from(row.querySelectorAll('th, td'), (cell) => cell.textContent))
}

describe('ScanState', () => {
  it('counts the source-days by kind and state, with the last scan', async () => {
    renderAt('/admin/market', { [MARKET]: json(overview) })
    const scan = await panel()
    expect(rows(scan)).toEqual([
      ['Kind', 'Accepted', 'Refused', 'Left out'],
      ['Archive option chains', '388', '2', '0'],
      ['Archive matrices', '126', '0', '0'],
      ['Candle files', '1,200', '3', '41'],
    ])
    expect(scan).toHaveTextContent('Last scan 2026-10-31 18:00: done')
    expect(scan).not.toHaveTextContent('registry')
  })

  it('says plainly when the last market scan failed', async () => {
    const scan = { ...overview.scan, last_scan: { status: 'failed', finished_ts: AT, error: 'the archive is unread' } }
    renderAt('/admin/market', { [MARKET]: json({ ...overview, scan }) })
    expect(await screen.findByRole('alert')).toHaveTextContent('The last market scan failed: the archive is unread')
  })

  it('says when no scan has run yet', async () => {
    renderAt('/admin/market', { [MARKET]: json({ ...overview, scan: { ...overview.scan, last_scan: null } }) })
    expect(await panel()).toHaveTextContent('No market scan has run yet')
  })

  it('queues a market scan after naming what it does, and says it may wait', async () => {
    const { sent } = renderAt('/admin/market', {
      [MARKET]: json(overview),
      [`POST ${SCAN}`]: json({ job_id: 'j1' }, 202),
    })
    await userEvent.click(await screen.findByRole('button', { name: 'Queue a market scan' }))
    expect(changes(sent)).toEqual([])
    await confirmChange(/Queue a market scan\. It is held while the session is open\./)
    expect(await screen.findByRole('status')).toHaveTextContent('The market scan is queued; it waits if the session is open')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toEqual({ method: 'POST', path: SCAN, csrf: 'the-csrf', body: undefined })
  })

  it('shows the refusal of a scan', async () => {
    renderAt('/admin/market', {
      [MARKET]: json(overview),
      [`POST ${SCAN}`]: json({ error: { code: 'unconfigured', message: 'the archive is not configured' } }, 422),
    })
    await userEvent.click(await screen.findByRole('button', { name: 'Queue a market scan' }))
    await confirmChange('market scan')
    expect(await screen.findByRole('alert')).toHaveTextContent('the archive is not configured')
  })
})
