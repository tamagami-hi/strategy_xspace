import { screen, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { renderAt } from '../../support/routed'
import { json } from './serve'

const USAGE = 'GET /api/v1/admin/usage'
const usage = (fields: object) => ({
  user: { id: 'u2', username: 'ann' },
  storage_bytes: 1024 ** 3,
  storage_known: true,
  runs: 12,
  sweeps: 2,
  analyses: 7,
  running_jobs: 1,
  last_login_ts: 1_793_449_800_000,
  ...fields,
})

describe('AdminUsagePage', () => {
  it('shows each user with their storage, counts, running jobs and last sign-in', async () => {
    renderAt('/admin/usage', { [USAGE]: json({ items: [usage({})] }) })
    const link = await screen.findByRole('link', { name: 'ann' })
    expect(link).toHaveAttribute('href', '/admin/users/u2')
    const row = link.closest('tr') as HTMLElement
    expect(within(row).getByText('1.00 GiB')).toBeInTheDocument()
    expect(within(row).getByText('12')).toBeInTheDocument()
    expect(within(row).getByText('2')).toBeInTheDocument()
    expect(within(row).getByText('7')).toBeInTheDocument()
    expect(within(row).getByText('1')).toBeInTheDocument()
    expect(within(row).getByText('2026-10-31 18:00')).toBeInTheDocument()
  })

  it('never states a storage total it does not know', async () => {
    renderAt('/admin/usage', { [USAGE]: json({ items: [usage({ storage_known: false })] }) })
    expect(await screen.findByText('at least 1.00 GiB')).toBeInTheDocument()
    expect(screen.getByText(/finished item has no counter/)).toBeInTheDocument()
  })

  it('leaves a sign-in that never happened blank', async () => {
    renderAt('/admin/usage', { [USAGE]: json({ items: [usage({ last_login_ts: null })] }) })
    const row = (await screen.findByRole('link', { name: 'ann' })).closest('tr') as HTMLElement
    expect(within(row).getAllByRole('cell').at(-1)).toHaveTextContent(/^$/)
  })

  it('shows why the usage could not be read', async () => {
    renderAt('/admin/usage', { [USAGE]: json({ error: { code: 'internal', message: 'the usage failed' } }, 500) })
    expect(await screen.findByRole('alert')).toHaveTextContent('the usage failed')
  })
})
