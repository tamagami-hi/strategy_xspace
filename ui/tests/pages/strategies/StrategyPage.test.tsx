import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { straddle, toDocument } from '../../../src/builder/draft'
import { CATALOGUE } from '../../builder/catalogue'
import { renderAt, signedIn } from '../../support/routed'
import { changes, json } from '../admin/serve'

const STRATEGY = '/api/v1/strategies/s1'
const DOCUMENT = { ...toDocument(straddle()), name: 'the straddle' }

const DETAIL = {
  id: 's1',
  name: 'the straddle',
  description: 'sells both sides',
  latest_version: 2,
  archived: false,
  created_ts: 0,
  updated_ts: 0,
  versions: [
    { version: 1, created_ts: Date.UTC(2026, 9, 1) },
    { version: 2, created_ts: Date.UTC(2026, 9, 2) },
  ],
  copied_from: null,
  owner_username: 'ann',
}

function stored(version: number, spec: unknown = DOCUMENT) {
  return json({ version, spec, schema_version: 1, created_ts: 0 })
}

const ROUTES = {
  'GET /api/v1/auth/me': signedIn('user'),
  'GET /api/v1/market/underlyings': json(CATALOGUE),
  [`GET ${STRATEGY}`]: json(DETAIL),
  [`GET ${STRATEGY}/versions/2`]: stored(2),
}

function preview() {
  return JSON.parse(screen.getByLabelText('The document as JSON').textContent ?? '{}')
}

async function opened(routes = {}, path = '/strategies/s1') {
  const rendered = renderAt(path, { ...ROUTES, ...routes })
  await screen.findByRole('heading', { name: 'the straddle' })
  await screen.findByLabelText('The document as JSON')
  return rendered
}

async function tab(name: string) {
  await userEvent.click(screen.getByRole('tab', { name }))
}

async function action(name: string) {
  await userEvent.click(await screen.findByRole('button', { name: 'More actions' }))
  await userEvent.click(screen.getByRole('menuitem', { name }))
}

describe('a strategy version', () => {
  it('opens the latest version read-only, in plain words and as its document, and lists the versions', async () => {
    await opened()
    expect(screen.getByText('sells both sides')).toBeInTheDocument()
    expect(screen.getByRole('heading', { name: 'Version 2' })).toBeInTheDocument()
    expect(screen.getByText(/^Sell 1 lot ATM CE and sell 1 lot ATM PE on NIFTY at 09:20\./)).toBeInTheDocument()
    expect(screen.queryByLabelText('Name')).not.toBeInTheDocument()
    expect(screen.getByLabelText('Version shown')).toHaveValue('2')
    await tab('Versions')
    const versions = within(screen.getByRole('list', { name: 'Versions' }))
    expect(versions.getByRole('link', { name: /Version 1/ })).toHaveAttribute('href', '/strategies/s1/v/1')
    expect(versions.getByRole('link', { name: /Version 2/ })).toHaveAttribute('aria-current', 'page')
    await tab('Definition')
    expect(preview()).toEqual(DOCUMENT)
  })

  it('picks the version shown', async () => {
    const { router } = await opened({ [`GET ${STRATEGY}/versions/1`]: stored(1, { ...DOCUMENT, name: 'older' }) })
    await userEvent.selectOptions(screen.getByLabelText('Version shown'), '1')
    await waitFor(() => expect(router.state.location.pathname).toBe('/strategies/s1/v/1'))
    expect(await screen.findByRole('heading', { name: 'Version 1' })).toBeInTheDocument()
  })

  it('opens the version the path names', async () => {
    await opened({ [`GET ${STRATEGY}/versions/1`]: stored(1, { ...DOCUMENT, name: 'older' }) }, '/strategies/s1/v/1')
    expect(await screen.findByRole('heading', { name: 'Version 1' })).toBeInTheDocument()
    expect(preview().name).toBe('older')
  })

  it('links to run setup and sweep setup of the version shown', async () => {
    await opened({ [`GET ${STRATEGY}/versions/1`]: stored(1) }, '/strategies/s1/v/1')
    expect(screen.getByRole('link', { name: 'Set up a run' })).toHaveAttribute('href', '/runs/new?strategy=s1&version=1')
    expect(screen.getByRole('link', { name: 'Set up a sweep' })).toHaveAttribute('href', '/sweeps/new?strategy=s1&version=1')
  })

  it('edits only a draft of the next version, and saves it as a new version', async () => {
    const { sent, router } = await opened({
      [`POST ${STRATEGY}/versions`]: json({ version: 3 }, 201),
      [`GET ${STRATEGY}/versions/3`]: stored(3),
    })
    await userEvent.click(screen.getByRole('button', { name: 'Edit as version 3' }))
    const name = screen.getByLabelText('Name')
    expect(name).toBeEnabled()
    await userEvent.clear(name)
    await userEvent.type(name, 'wider')
    expect(preview().name).toBe('wider')
    await userEvent.click(screen.getByRole('button', { name: 'Save as new version' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/strategies/s1/v/3'))
    expect(changes(sent)).toEqual([
      { method: 'POST', path: `${STRATEGY}/versions`, csrf: 'the-csrf', body: { spec: { ...DOCUMENT, name: 'wider' } } },
    ])
  })

  it('throws the draft away and shows the saved version again', async () => {
    await opened()
    await userEvent.click(screen.getByRole('button', { name: 'Edit as version 3' }))
    await userEvent.type(screen.getByLabelText('Name'), ' more')
    await userEvent.click(screen.getByRole('button', { name: 'Discard the draft' }))
    expect(screen.queryByLabelText('Name')).not.toBeInTheDocument()
    expect(preview().name).toBe('the straddle')
  })

  it('keeps the tab chosen and the draft through a tab switch and a visit elsewhere', async () => {
    const { router } = await opened()
    await userEvent.click(screen.getByRole('button', { name: 'Edit as version 3' }))
    await userEvent.type(screen.getByLabelText('Name'), ' wider')
    await tab('Versions')
    await act(() => router.navigate({ to: '/strategies' }))
    await act(() => router.navigate({ to: '/strategies/$id', params: { id: 's1' } }))
    expect(await screen.findByRole('tab', { name: 'Versions', selected: true })).toBeInTheDocument()
    await tab('Definition')
    expect(await screen.findByLabelText('Name')).toHaveValue('the straddle wider')
  })

  it('forgets the draft once it is saved as a new version', async () => {
    const { router } = await opened({
      [`POST ${STRATEGY}/versions`]: json({ version: 3 }, 201),
      [`GET ${STRATEGY}/versions/3`]: stored(3),
    })
    await userEvent.click(screen.getByRole('button', { name: 'Edit as version 3' }))
    await userEvent.type(screen.getByLabelText('Name'), ' wider')
    await userEvent.click(screen.getByRole('button', { name: 'Save as new version' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/strategies/s1/v/3'))
    await act(() => router.navigate({ to: '/strategies/$id/v/$version', params: { id: 's1', version: '2' } }))
    expect(await screen.findByRole('heading', { name: 'Version 2' })).toBeInTheDocument()
    expect(screen.queryByLabelText('Name')).not.toBeInTheDocument()
  })

  it('shows what the form cannot hold as JSON, naming it and offering no edit in the form', async () => {
    const spec = { ...DOCUMENT, overall_risk: { ...DOCUMENT.overall_risk, hybrid_stop_loss: { mode: 'x' } } }
    await opened({ [`GET ${STRATEGY}/versions/2`]: stored(2, spec) })
    expect(screen.getByText('This version holds what the form cannot show, so it opens as JSON: /overall_risk/hybrid_stop_loss')).toBeInTheDocument()
    expect(screen.queryByLabelText('Name')).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: /^Edit as version/ })).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Edit as JSON' })).toBeInTheDocument()
    expect(preview()).toEqual(spec)
    expect(screen.getByRole('link', { name: 'Set up a run' })).toBeInTheDocument()
  })

  it('validates the version, marking fields by path and listing warnings', async () => {
    await opened({
      'POST /api/v1/strategies/validate': json(
        {
          error: {
            code: 'validation_failed',
            message: 'the strategy document is refused',
            details: [{ path: '/legs/0/lots', problem: 'E_TYPE', message: 'lots is a whole number' }],
          },
        },
        400,
      ),
    })
    await userEvent.click(screen.getByRole('button', { name: 'Validate' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('/legs/0/lots: lots is a whole number')
    await userEvent.click(screen.getByRole('button', { name: 'Edit as version 3' }))
    expect(within(screen.getByRole('group', { name: 'Leg 1' })).getByLabelText('Lots')).toHaveAttribute('aria-invalid', 'true')
  })

  it('lists the warnings of a valid version', async () => {
    await opened({
      'POST /api/v1/strategies/validate': json({
        valid: true,
        warnings: [{ code: 'W_SLIPPAGE_UNSET', path: '/slippage/pct_of_premium', message: 'the slippage is unset' }],
      }),
    })
    await userEvent.click(screen.getByRole('button', { name: 'Validate' }))
    expect(await screen.findByRole('status')).toHaveTextContent('W_SLIPPAGE_UNSET: the slippage is unset')
    await userEvent.click(screen.getByRole('button', { name: 'Edit as version 3' }))
    expect(screen.getByRole('list', { name: 'Execution: warnings' })).toBeInTheDocument()
    expect(within(screen.getByRole('navigation', { name: 'Sections' })).getByRole('button', { name: 'Execution, has a warning' })).toBeInTheDocument()
  })

  it('copies the JSON', async () => {
    await opened()
    const writeText = vi.fn(async () => {})
    vi.stubGlobal('navigator', { ...navigator, clipboard: { writeText } })
    await userEvent.click(screen.getByRole('button', { name: 'Copy the JSON' }))
    expect(writeText).toHaveBeenCalledWith(JSON.stringify(DOCUMENT, null, 2))
    expect(await screen.findByText('Copied.')).toBeInTheDocument()
  })

  it('says when it could not copy', async () => {
    await opened()
    vi.stubGlobal('navigator', { ...navigator, clipboard: { writeText: async () => Promise.reject(new Error('denied')) } })
    await userEvent.click(screen.getByRole('button', { name: 'Copy the JSON' }))
    expect(await screen.findByText('The browser refused: select the text instead.')).toBeInTheDocument()
  })

  it('says why a strategy cannot be read', async () => {
    renderAt('/strategies/s9', {
      'GET /api/v1/strategies/s9': json({ error: { code: 'internal', message: 'the database is unavailable' } }, 500),
    })
    expect(await screen.findByRole('alert')).toHaveTextContent('the database is unavailable')
  })
})

describe('giving a copy and keeping the strategy', () => {
  it('gives a chosen version to each user picked from the list', async () => {
    const { sent } = await opened({
      'GET /api/v1/users/directory': json({ items: [{ id: 'u2', username: 'bob' }, { id: 'u3', username: 'cam' }] }),
      [`POST ${STRATEGY}/copy`]: json({ strategy_id: 's2', version: 1 }, 201),
    })
    await tab('Sharing')
    const give = within(screen.getByRole('group', { name: 'Give a copy' }))
    await userEvent.click(await give.findByRole('checkbox', { name: 'bob' }))
    await userEvent.click(give.getByRole('checkbox', { name: 'cam' }))
    await userEvent.selectOptions(give.getByLabelText('Version'), '1')
    await userEvent.click(give.getByRole('button', { name: 'Give a copy' }))
    const told = await give.findByRole('list', { name: 'What was sent' })
    expect(within(told).getAllByRole('listitem').map((line) => line.textContent)).toEqual([
      'bob has a copy of version 1',
      'cam has a copy of version 1',
    ])
    expect(changes(sent)).toEqual([
      { method: 'POST', path: `${STRATEGY}/copy`, csrf: 'the-csrf', body: { grantee_username: 'bob', version: 1 } },
      { method: 'POST', path: `${STRATEGY}/copy`, csrf: 'the-csrf', body: { grantee_username: 'cam', version: 1 } },
    ])
  })

  it('names a user who could not be given a copy and keeps only them chosen', async () => {
    await opened({
      'GET /api/v1/users/directory': json({ items: [{ id: 'u9', username: 'nobody' }, { id: 'u2', username: 'bob' }] }),
      [`POST ${STRATEGY}/copy`]: (body: unknown) =>
        (body as { grantee_username: string }).grantee_username === 'nobody'
          ? Response.json({ error: { code: 'not_found', message: 'not found' } }, { status: 404 })
          : Response.json({ strategy_id: 's2', version: 2 }, { status: 201 }),
    })
    await tab('Sharing')
    const give = within(screen.getByRole('group', { name: 'Give a copy' }))
    expect(give.getByRole('button', { name: 'Give a copy' })).toBeDisabled()
    await userEvent.click(await give.findByRole('checkbox', { name: 'nobody' }))
    await userEvent.click(give.getByRole('checkbox', { name: 'bob' }))
    await userEvent.click(give.getByRole('button', { name: 'Give a copy' }))
    expect(await give.findByRole('list', { name: 'What was sent' })).toHaveTextContent(
      'nobody: no active account has that username',
    )
    expect(give.getByText('1 chosen: nobody')).toBeInTheDocument()
    expect(give.getByRole('checkbox', { name: 'nobody' })).toBeChecked()
    expect(give.getByRole('checkbox', { name: 'bob' })).not.toBeChecked()
  })

  it('names who a copied strategy came from', async () => {
    const copied = { ...DETAIL, copied_from: { strategy_id: 's9', version: 4, owner_username: 'ann' } }
    await opened({ [`GET ${STRATEGY}`]: json(copied) })
    expect(screen.getByText('A copy of version 4 from ann')).toBeInTheDocument()
  })

  it('archives the strategy and brings it back', async () => {
    const { sent } = await opened({ [`PATCH ${STRATEGY}`]: json({ ...DETAIL, archived: true }) })
    await action('Archive')
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toMatchObject({ method: 'PATCH', body: { archived: true } })
  })

  it('offers to bring back an archived strategy', async () => {
    const { sent } = await opened({
      [`GET ${STRATEGY}`]: json({ ...DETAIL, archived: true }),
      [`PATCH ${STRATEGY}`]: json(DETAIL),
    })
    expect(screen.getByText('Archived')).toBeInTheDocument()
    await action('Bring back')
    await waitFor(() => expect(changes(sent)[0]).toMatchObject({ body: { archived: false } }))
  })
})

describe("an admin on a strategy", () => {
  const OWN_LIST = 'GET /api/v1/strategies?archived=true&limit=500'
  const CONTROLS = ['More actions', 'Edit as version 3']
  const asAdmin = (own: unknown[]) => ({
    'GET /api/v1/auth/me': signedIn('admin'),
    [OWN_LIST]: json({ items: own, next_cursor: null, total: own.length }),
    [`GET ${STRATEGY}/holdout`]: json({ error: { code: 'not_found', message: 'not found' } }, 404),
  })

  it("keeps the admin to reading another user's strategy, and names its owner on a direct address", async () => {
    await opened({ ...asAdmin([]), [`GET ${STRATEGY}`]: json({ ...DETAIL, owner_username: 'ben' }) })
    expect(await screen.findByText("Read only: ben's")).toBeInTheDocument()
    for (const name of CONTROLS) {
      expect(screen.queryByRole('button', { name })).not.toBeInTheDocument()
    }
    expect(screen.queryByRole('link', { name: 'Set up a run' })).not.toBeInTheDocument()
    expect(screen.queryByRole('link', { name: 'Set up a sweep' })).not.toBeInTheDocument()
    expect(screen.getByLabelText('The document as JSON')).toBeInTheDocument()
    await tab('Hold-out')
    expect(await screen.findByText('No hold-out is locked.')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Lock a hold-out' })).not.toBeInTheDocument()
    await tab('Sharing')
    expect(screen.getByText('Only its owner gives copies.')).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Give a copy' })).not.toBeInTheDocument()
  })

  it('leaves every control on the admin own strategy', async () => {
    await opened(asAdmin([{ id: 's1' }]))
    await action('Archive')
    expect(screen.getByRole('button', { name: 'Edit as version 3' })).toBeInTheDocument()
    expect(screen.queryByText(/^Read only:/)).not.toBeInTheDocument()
  })

  it("knows the admin's own strategy from its owner, without the list and when the list fails", async () => {
    const failed = json({ error: { code: 'internal', message: 'the database is unavailable' } }, 500)
    await opened({ ...asAdmin([]), [OWN_LIST]: failed })
    expect(await screen.findByRole('button', { name: 'More actions' })).toBeInTheDocument()
    expect(screen.queryByText(/^Read only:/)).not.toBeInTheDocument()
  })

  it('never asks the list for a user, who can only reach their own', async () => {
    const { sent } = await opened()
    expect(await screen.findByRole('button', { name: 'More actions' })).toBeInTheDocument()
    expect(sent.some((each) => each.path.includes('archived=true'))).toBe(false)
  })
})
