import { cleanup, screen, within } from '@testing-library/react'
import { beforeEach, describe, expect, it } from 'vitest'
import { json } from '../admin/serve'
import { CLOSED } from '../../support/routed'
import {
  ADMIN_MARKET_PATH,
  HEALTH_PATH,
  OPEN,
  STATUS_PATH,
  USAGE_PATH,
  overview,
  renderHome,
  renderPlainHome,
  usage,
} from './homeFixtures'

const CLOSE_1540 = Date.UTC(2026, 10, 23, 10, 10)

function pairs(region: HTMLElement) {
  const terms = within(region).getAllByRole('term').map((term) => term.textContent)
  const values = within(region).getAllByRole('definition').map((value) => value.textContent)
  return terms.map((term, at) => [term, values[at]])
}

async function card(name: string) {
  return screen.findByRole('region', { name })
}

describe("the home's data card", () => {
  beforeEach(() => localStorage.clear())

  it("names the session, whether backtests run through it, the archive's newest day and what can be backtested", async () => {
    renderPlainHome({ [STATUS_PATH]: json(OPEN) })
    const data = await card('Data and market')
    expect(pairs(data)).toEqual([
      ['Market session', 'open until 15:30'],
      ['Backtests in the session', 'run through it'],
      ['Newest archived day', '2026-11-20'],
      ['Backtestable', '1 of 2 underlyings'],
    ])
    expect(within(data).getByRole('link', { name: 'Replay a day' })).toHaveAttribute('href', '/replay')
  })

  it('says when the hold keeps work back until the close, and that it holds nothing while closed', async () => {
    const held = { ...OPEN, hold_on: true, work_held: true, held_jobs: 2, queued_work_starts_ts: CLOSE_1540 }
    renderPlainHome({ [STATUS_PATH]: json(held) })
    const data = await card('Data and market')
    expect(pairs(data)[1]).toEqual(['Backtests in the session', 'held: 2 jobs wait until 15:40'])
    cleanup()
    renderPlainHome({ [STATUS_PATH]: json({ ...OPEN, session_open: false, hold_on: true }) })
    expect(pairs(await card('Data and market'))[1]).toEqual(['Backtests in the session', 'held while it is open'])
  })

  it('says there is no session today, and leaves the hold out', async () => {
    renderPlainHome({ [STATUS_PATH]: json(CLOSED) })
    const data = await card('Data and market')
    expect(pairs(data).slice(0, 2)).toEqual([
      ['Market session', 'no session today'],
      ['Newest archived day', '2026-11-20'],
    ])
  })

  it('adds the source-days scanned, the replay store and the candles for the admin, and links to the scans page', async () => {
    renderHome({ [STATUS_PATH]: json(OPEN) })
    const data = await card('Data and market')
    expect(pairs(data).slice(4)).toEqual([
      ['Market scan', '1,722 source-days scanned'],
      ['Replay store', '84 days'],
      ['Candles', 'not configured'],
    ])
    expect(within(data).getByRole('link', { name: 'Archive and scans' })).toHaveAttribute('href', '/admin/market')
  })

  it.each([
    [{ configured: true, available: true }, 'available'],
    [{ configured: true, available: false }, 'cannot be read'],
  ])('says the candle folder is %o as "%s"', async (candles, said) => {
    renderHome({ [STATUS_PATH]: json(OPEN), [ADMIN_MARKET_PATH]: json(overview({ candles })) })
    expect(pairs(await card('Data and market')).at(-1)).toEqual(['Candles', said])
  })
})

describe("the home's admin card", () => {
  beforeEach(() => localStorage.clear())

  it('names the accounts, the results stored, the store against its budget and a healthy service, each linked', async () => {
    renderHome({
      [USAGE_PATH]: json({ items: [usage('admin', 1024), usage('ann', 2048, { running_jobs: 1 })] }),
    })
    const admin = await card('Admin')
    expect(pairs(admin)).toEqual([
      ['Accounts', '2 accounts, 1 with work running'],
      ['Results stored', '3.00 KiB'],
      ['Replay store', '5.00 GiB of its 20 GiB budget'],
      ['Repo rate', "agrees with RBI's figures"],
      ['Service', 'healthy'],
    ])
    const links = within(admin)
      .getAllByRole('link')
      .map((link) => [link.textContent, link.getAttribute('href')])
    expect(links).toEqual([
      ['Service health', '/admin/health'],
      ['Accounts', '/admin/users'],
      ['Results stored', '/admin/usage'],
      ['Replay store', '/admin/storage'],
      ['Repo rate', '/admin/rates'],
      ['Service', '/admin/health'],
    ])
    expect(within(admin).queryByRole('list', { name: 'Problems' })).not.toBeInTheDocument()
  })

  it('names every service problem: the database, a failed market scan and a failed lot refresh', async () => {
    renderHome({
      [HEALTH_PATH]: json({ status: 'ok', db: 'unreachable', version: '0.1.0' }),
      [USAGE_PATH]: json({ items: [usage('admin', 1024, { storage_known: false })] }),
      [ADMIN_MARKET_PATH]: json(
        overview({
          scan: {
            source_days: {
              archive_chain: { accepted: 3, refused: 0, left_out: 0 },
              archive_matrix: { accepted: 0, refused: 0, left_out: 0 },
              candle: { accepted: 0, refused: 0, left_out: 0 },
            },
            last_scan: { status: 'failed', finished_ts: 0, error: 'the archive is unread' },
          },
          store: { configured: false, budget_gib: null, used_bytes: 0, stored_days: 0, days: [] },
          lot_refresh: { configured: true, last: { status: 'failed', finished_ts: 0, error: 'the master answered 503', summary: null } },
          rate_import: {
            configured: true,
            last: { job_id: 'j1', status: 'failed', finished_ts: 0, error: 'no changes.json', summary: null },
            folder_changed: false,
            open: 0,
          },
        }),
      ),
    })
    const admin = await card('Admin')
    expect(pairs(admin)).toEqual([
      ['Accounts', '1 account'],
      ['Results stored', 'at least 1.00 KiB'],
      ['Replay store', 'no budget set'],
      ['Repo rate', "agrees with RBI's figures"],
      ['Service', 'the database is unreachable'],
    ])
    const problems = within(admin).getByRole('list', { name: 'Problems' })
    expect(within(problems).getAllByRole('listitem').map((item) => item.textContent)).toEqual([
      'The last market scan failed: the archive is unread',
      'The last lot refresh failed: the master answered 503',
      'The last rate import failed: no changes.json',
    ])
  })

  it("counts what is open against RBI's figures, and says when the import is not configured", async () => {
    renderHome({ [ADMIN_MARKET_PATH]: json(overview({ rate_import: { configured: true, last: null, folder_changed: false, open: 3 } })) })
    const open = (await card('Admin')).querySelector('[data-tone="problem"]')
    expect(open).toHaveTextContent("3 open against RBI's figures")
    cleanup()
    renderHome({ [ADMIN_MARKET_PATH]: json(overview({ rate_import: { configured: false, last: null, folder_changed: null, open: 0 } })) })
    expect(pairs(await card('Admin'))[3]).toEqual(['Repo rate', 'import not configured'])
  })

  it('says when the service did not answer at all', async () => {
    renderHome({ [HEALTH_PATH]: json({ error: { code: 'internal', message: 'down' } }, 502) })
    const admin = await card('Admin')
    expect(pairs(admin)[4]).toEqual(['Service', 'did not answer'])
    expect(within(admin).queryByRole('list', { name: 'Problems' })).not.toBeInTheDocument()
  })
})
