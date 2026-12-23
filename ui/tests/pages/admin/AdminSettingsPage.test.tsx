import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { renderAt } from '../../support/routed'
import { type Route, changes, confirmChange, json } from './serve'

const SETTINGS = '/api/v1/admin/settings'
const setting = (key: string, value: number | boolean | null, by: string | null = null) => ({
  key,
  value,
  updated_by: by && { id: 'u1', username: by },
  updated_ts: by && 1_793_449_800_000,
})
const ALL = [
  setting('cache_budget_gib', null),
  setting('default_user_quota_bytes', null),
  setting('market_hours_hold', null),
  setting('max_analysis_jobs', 2),
  setting('max_builder_jobs', 2),
  setting('max_jobs_per_user', 1, 'admin'),
  setting('max_queued_jobs_per_user', 50),
  setting('max_replays_per_user', 1),
  setting('max_trials_per_sweep', 5000),
]

function open(routes: Record<string, Route> = {}, items: unknown[] = ALL) {
  return renderAt('/admin/settings', {
    [`GET ${SETTINGS}?limit=50`]: json({ items, next_cursor: null, total: items.length }),
    ...routes,
  })
}

describe('AdminSettingsPage', () => {
  it('lists each setting with its meaning, its value and who last changed it', async () => {
    open()
    const row = (await screen.findByText('Running jobs per user; the rest queue')).closest('tr') as HTMLElement
    expect(within(row).getByLabelText('max_jobs_per_user')).toHaveValue('1')
    expect(within(row).getByText('admin, 2026-10-31 18:00')).toBeInTheDocument()
    expect(screen.getByText('Trials in one sweep or walk-forward')).toBeInTheDocument()
  })

  it('changes a count, naming the old value and the new', async () => {
    const { sent } = open({ [`PUT ${SETTINGS}/max_jobs_per_user`]: json(setting('max_jobs_per_user', 2, 'admin')) })
    const field = await screen.findByLabelText('max_jobs_per_user')
    await userEvent.clear(field)
    await userEvent.type(field, '2')
    await userEvent.click(screen.getByRole('button', { name: 'Change max_jobs_per_user' }))
    expect(changes(sent)).toEqual([])
    await confirmChange('Change max_jobs_per_user from 1 to 2')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toEqual({
      method: 'PUT',
      path: `${SETTINGS}/max_jobs_per_user`,
      csrf: 'the-csrf',
      body: { value: 2 },
    })
  })

  it('shows the server refusal with its detail', async () => {
    open({
      [`PUT ${SETTINGS}/max_jobs_per_user`]: json(
        {
          error: {
            code: 'validation_failed',
            message: 'the setting is refused',
            details: [{ path: 'value', problem: 'max_jobs_per_user may not exceed max_builder_jobs' }],
          },
        },
        400,
      ),
    })
    const field = await screen.findByLabelText('max_jobs_per_user')
    await userEvent.clear(field)
    await userEvent.type(field, '9')
    await userEvent.click(screen.getByRole('button', { name: 'Change max_jobs_per_user' }))
    await confirmChange('from 1 to 9')
    expect(await screen.findByText('value: max_jobs_per_user may not exceed max_builder_jobs')).toBeInTheDocument()
  })

  it('never sends a value that is not a whole number', async () => {
    const { sent } = open()
    const field = await screen.findByLabelText('max_jobs_per_user')
    await userEvent.clear(field)
    await userEvent.type(field, 'two')
    await userEvent.click(screen.getByRole('button', { name: 'Change max_jobs_per_user' }))
    expect(screen.queryByRole('alertdialog')).not.toBeInTheDocument()
    expect(changes(sent)).toEqual([])
  })

  it('shows the market-hours hold off when unset and turns it on after a confirmation', async () => {
    const hold = 'market_hours_hold'
    const { sent } = open({ [`PUT ${SETTINGS}/${hold}`]: json(setting(hold, true, 'admin')) })
    const meaning = await screen.findByText(/^The market-hours hold:/)
    const row = meaning.closest('tr') as HTMLElement
    expect(meaning).toHaveTextContent("wait for the close while either exchange's F&O session is open")
    expect(within(row).getByText('off')).toBeInTheDocument()
    await userEvent.click(within(row).getByRole('button', { name: 'Turn the hold on' }))
    expect(changes(sent)).toEqual([])
    await confirmChange('Change market_hours_hold from off to on')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toMatchObject({ method: 'PUT', path: `${SETTINGS}/${hold}`, body: { value: true } })
  })

  it('turns the hold off when it is on', async () => {
    const hold = 'market_hours_hold'
    const { sent } = open({ [`PUT ${SETTINGS}/${hold}`]: json(setting(hold, false, 'admin')) }, [setting(hold, true)])
    const row = (await screen.findByText('on')).closest('tr') as HTMLElement
    await userEvent.click(within(row).getByRole('button', { name: 'Turn the hold off' }))
    await confirmChange('Change market_hours_hold from on to off')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({ value: false })
  })

  it('sets a default quota in bytes and takes it away with an empty field', async () => {
    const { sent } = open(
      { [`PUT ${SETTINGS}/default_user_quota_bytes`]: json(setting('default_user_quota_bytes', null, 'admin')) },
      [setting('default_user_quota_bytes', 1024 ** 3)],
    )
    expect(await screen.findByText('1.00 GiB')).toBeInTheDocument()
    await userEvent.clear(screen.getByLabelText('default_user_quota_bytes'))
    await userEvent.click(screen.getByRole('button', { name: 'Change default_user_quota_bytes' }))
    await confirmChange('Change default_user_quota_bytes from 1.00 GiB to no quota')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0].body).toEqual({ value: null })
  })

  it('says no default quota is set rather than showing a number', async () => {
    open()
    expect(await screen.findByText('no quota')).toBeInTheDocument()
  })

  it("shows the test stack profile's rows read-only, and its counts unused while jobs start by free room", async () => {
    open({}, [
      setting('builder_job_memory_mib', 1536),
      setting('job_room', true),
      setting('max_analysis_jobs', 2),
      setting('max_builder_jobs', 2),
      setting('max_jobs_per_user', 2),
    ])
    const room = (await screen.findByText(/^Builder jobs start by free room/)).closest('tr') as HTMLElement
    expect(within(room).getByText('on')).toBeInTheDocument()
    expect(within(room).getByText("Written by the test stack's profile")).toBeInTheDocument()
    expect(within(room).queryByRole('button')).not.toBeInTheDocument()
    const budget = screen.getByText(/^A builder job's memory budget/).closest('tr') as HTMLElement
    expect(within(budget).getByText('1536 MiB')).toBeInTheDocument()
    expect(within(budget).queryByRole('button')).not.toBeInTheDocument()
    for (const key of ['max_builder_jobs', 'max_jobs_per_user']) {
      const row = screen.getByLabelText(key).closest('tr') as HTMLElement
      expect(within(row).getByText('2, not used: builder jobs start by free room')).toBeInTheDocument()
    }
    const analyses = screen.getByLabelText('max_analysis_jobs').closest('tr') as HTMLElement
    expect(within(analyses).getByText('2')).toBeInTheDocument()
  })

  it('counts builder jobs again while the profile has room mode off, and says an unset budget holds them', async () => {
    open({}, [setting('builder_job_memory_mib', null), setting('job_room', false), setting('max_builder_jobs', 2)])
    const room = (await screen.findByText(/^Builder jobs start by free room/)).closest('tr') as HTMLElement
    expect(within(room).getByText('off')).toBeInTheDocument()
    const budget = screen.getByText(/^A builder job's memory budget/).closest('tr') as HTMLElement
    expect(within(budget).getByText('unset')).toBeInTheDocument()
    expect(screen.getByText(/^A builder job's memory budget/)).toHaveTextContent('unset, no builder job starts')
    const builders = screen.getByLabelText('max_builder_jobs').closest('tr') as HTMLElement
    expect(within(builders).getByText('2')).toBeInTheDocument()
  })

  it('sends the budget to the storage page, which owns it, and says it is unset', async () => {
    open()
    const link = await screen.findByRole('link', { name: 'Change it on the storage page' })
    expect(link).toHaveAttribute('href', '/admin/storage')
    const row = link.closest('tr') as HTMLElement
    expect(within(row).getByText('unset')).toBeInTheDocument()
    expect(screen.queryByLabelText('cache_budget_gib')).not.toBeInTheDocument()
  })
})

describe('AdminSettingsPage, the Claude settings', () => {
  it('describes both and sends the switch to its own page', async () => {
    open({}, [...ALL, setting('mcp_enabled', false), setting('mcp_max_clients', null)])
    const on = (await screen.findByText(/Whether Claude may connect at all/)).closest('tr') as HTMLElement
    expect(within(on).getByText('off')).toBeInTheDocument()
    expect(within(on).getByRole('link', { name: 'Change it on the Claude connections page' })).toHaveAttribute(
      'href',
      '/admin/claude',
    )
    const most = screen.getByText('Claude connections live at once; empty means no limit').closest('tr') as HTMLElement
    expect(within(most).getByLabelText('mcp_max_clients')).not.toBeRequired()
  })
})
