import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it, vi } from 'vitest'
import { changes, json, me } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { DETAIL } from './fixtures'
import { ME, RUN, runRoutes } from './serveRun'

vi.mock('lightweight-charts', async () => (await import('./plotting')).fakeCharts())
vi.mock('../../src/charts/PlotlyFigure', async () => (await import('./plotting')).fakeFigure())

const SHARES = `${RUN}/shares`
const ADMINS = { ...DETAIL, owner: { username: 'admin' } }
const BEN = { grantee: { id: 'u2', username: 'ben' }, created_ts: 1792381801000 }
const CAM = { id: 'u3', username: 'cam' }
const DEE = { id: 'u4', username: 'dee' }
const DIRECTORY = 'GET /api/v1/users/directory'

describe('sharing a run', () => {
  it('lists who the run is shared with, shares it with users picked from the list and removes each', async () => {
    let items = [BEN]
    const { sent } = renderAt(
      '/runs/r1',
      runRoutes({
        [DIRECTORY]: json({ items: [BEN.grantee, CAM, DEE] }),
        [`GET ${SHARES}`]: () => Response.json({ items }),
        [`POST ${SHARES}`]: (body) => {
          const username = (body as { grantee_username: string }).grantee_username
          items = [...items, { grantee: username === 'cam' ? CAM : DEE, created_ts: 1792381802000 }]
          return Response.json(items.at(-1), { status: 201 })
        },
        [`DELETE ${SHARES}/u2`]: () => {
          items = items.filter((each) => each.grantee.id !== 'u2')
          return new Response(null, { status: 204 })
        },
      }),
    )
    await userEvent.click(await screen.findByRole('button', { name: 'Share' }))
    const shared = await screen.findByRole('region', { name: 'Share' })
    const list = within(shared).getByRole('list', { name: 'Shared with' })
    expect(await within(list).findByText('ben')).toBeInTheDocument()
    const picker = within(within(shared).getByRole('group', { name: 'Share with' }))
    await userEvent.click(await picker.findByRole('checkbox', { name: 'cam' }))
    await userEvent.click(picker.getByRole('checkbox', { name: 'dee' }))
    await userEvent.click(within(shared).getByRole('button', { name: 'Share read-only' }))
    expect(await within(list).findByText('dee')).toBeInTheDocument()
    expect(within(list).getByText('cam')).toBeInTheDocument()
    expect(picker.getByText('Nobody chosen')).toBeInTheDocument()
    await userEvent.click(within(shared).getByRole('button', { name: 'Remove ben' }))
    await waitFor(() => expect(within(list).queryByText('ben')).not.toBeInTheDocument())
    expect(changes(sent)).toEqual([
      { method: 'POST', path: SHARES, csrf: 'the-csrf', body: { grantee_username: 'cam' } },
      { method: 'POST', path: SHARES, csrf: 'the-csrf', body: { grantee_username: 'dee' } },
      { method: 'DELETE', path: `${SHARES}/u2`, csrf: 'the-csrf', body: undefined },
    ])
  })

  it('says when nobody has it, names a user it could not be shared with and keeps only them chosen', async () => {
    renderAt(
      '/runs/r1',
      runRoutes({
        [DIRECTORY]: json({ items: [CAM, DEE] }),
        [`GET ${SHARES}`]: json({ items: [] }),
        [`POST ${SHARES}`]: (body) =>
          (body as { grantee_username: string }).grantee_username === 'cam'
            ? Response.json({ error: { code: 'not_found', message: 'not found' } }, { status: 404 })
            : Response.json({ grantee: DEE, created_ts: 1792381802000 }, { status: 201 }),
      }),
    )
    await userEvent.click(await screen.findByRole('button', { name: 'Share' }))
    const shared = await screen.findByRole('region', { name: 'Share' })
    expect(await within(shared).findByText('Shared with nobody yet')).toBeInTheDocument()
    expect(within(shared).getByRole('button', { name: 'Share read-only' })).toBeDisabled()
    await userEvent.click(await within(shared).findByRole('checkbox', { name: 'cam' }))
    await userEvent.click(within(shared).getByRole('checkbox', { name: 'dee' }))
    await userEvent.click(within(shared).getByRole('button', { name: 'Share read-only' }))
    const told = await within(shared).findByRole('list', { name: 'What was sent' })
    expect(told).toHaveTextContent('cam: no active account has that username')
    expect(within(shared).getByText('1 chosen: cam')).toBeInTheDocument()
    expect(within(shared).getByRole('checkbox', { name: 'cam' })).toBeChecked()
    expect(within(shared).getByRole('checkbox', { name: 'dee' })).not.toBeChecked()
  })

  it('offers a grantee no Share and no controls, and says whose the run is', async () => {
    renderAt('/runs/r1', runRoutes({ [`GET ${RUN}`]: json({ ...DETAIL, shared_by: 'ben' }) }))
    expect(await screen.findByText('Read only: shared by ben')).toBeInTheDocument()
    await screen.findByRole('group', { name: 'Net profit' })
    expect(screen.queryByRole('button', { name: 'Share' })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Adjust' })).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Choose the view' })).toBeInTheDocument()
  })

  it("keeps an admin to reading another user's run, and names its owner on a direct address", async () => {
    const notOwner = json({ error: { code: 'not_found', message: 'not found' } }, 404)
    renderAt('/runs/r1', runRoutes({ [ME]: me(), [`GET ${SHARES}`]: notOwner }))
    expect(await screen.findByText("Read only: ann's")).toBeInTheDocument()
    await screen.findByRole('group', { name: 'Net profit' })
    expect(screen.queryByRole('button', { name: 'Share' })).not.toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Adjust' })).not.toBeInTheDocument()
  })

  it('lets an admin adjust and share a run of their own', async () => {
    renderAt('/runs/r1', runRoutes({ [ME]: me(), [`GET ${RUN}`]: json(ADMINS), [`GET ${SHARES}`]: json({ items: [] }) }))
    expect(await screen.findByRole('button', { name: 'Adjust' })).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Share' })).toBeInTheDocument()
    expect(screen.queryByText(/^Read only:/)).not.toBeInTheDocument()
  })

  it("knows an admin's own run from its owner, while the shares are read and when their read fails", async () => {
    const pending = new Promise<Response>(() => undefined)
    const first = renderAt('/runs/r1', runRoutes({ [ME]: me(), [`GET ${RUN}`]: json(ADMINS), [`GET ${SHARES}`]: (() => pending) as never }))
    expect(await screen.findByRole('button', { name: 'Adjust' })).toBeInTheDocument()
    first.view.unmount()
    const failed = json({ error: { code: 'internal', message: 'the database is unavailable' } }, 500)
    renderAt('/runs/r1', runRoutes({ [ME]: me(), [`GET ${RUN}`]: json(ADMINS), [`GET ${SHARES}`]: failed }))
    expect(await screen.findByRole('button', { name: 'Adjust' })).toBeInTheDocument()
    expect(screen.queryByText(/^Read only:/)).not.toBeInTheDocument()
  })

  it('names the view on every tab', async () => {
    renderAt('/runs/r1', runRoutes())
    const tabs = await screen.findByRole('tablist', { name: 'Run result' })
    for (const tab of within(tabs).getAllByRole('tab')) {
      await userEvent.click(tab)
      expect(within(screen.getByLabelText('The view shown')).getByText(/^The base view/)).toBeInTheDocument()
    }
  })
})
