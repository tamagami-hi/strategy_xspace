import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { renderAt, signedIn } from '../../support/routed'
import { type Route, changes, confirmChange, json, me } from '../admin/serve'
import { RUNS_PATH, STRATEGIES_PATH, page, run } from '../runs/fixtures'
import { ACCOUNTS, BOB, CAM, DEE, GIVEN, GRACE, STRADDLE, given } from './fixtures'

const DIRECTORY = 'GET /api/v1/users/directory'
const GIVEN_PATH = 'GET /api/v1/shares/given?limit=100'
const ALL_SHARES = 'GET /api/v1/admin/shares?limit=100'
const NOT_FOUND = json({ error: { code: 'not_found', message: 'not found' } }, 404)

function routes(extra: Record<string, Route> = {}) {
  return {
    'GET /api/v1/auth/me': signedIn('user'),
    [RUNS_PATH]: json(page([run('r1', { name: 'October' })])),
    [STRATEGIES_PATH]: json(page([STRADDLE])),
    [DIRECTORY]: json({ items: [BOB, CAM, DEE] }),
    [GIVEN_PATH]: json(page([])),
    ...extra,
  }
}

async function pick(names: string[]) {
  const picker = within(await screen.findByRole('group', { name: 'Share with' }))
  for (const name of names) {
    await userEvent.click(await picker.findByRole('checkbox', { name }))
  }
}

describe('the Share page', () => {
  it('shares a run read-only with two users picked from the list, and names a refusal', async () => {
    const { sent } = renderAt(
      '/share',
      routes({
        'POST /api/v1/runs/r1/shares': (body) =>
          (body as { grantee_username: string }).grantee_username === 'cam'
            ? NOT_FOUND(body)
            : Response.json({ grantee: BOB, created_ts: 0 }, { status: 201 }),
      }),
    )
    expect(await screen.findByRole('heading', { level: 1, name: 'Share' })).toBeInTheDocument()
    await userEvent.selectOptions(await screen.findByLabelText('Run'), 'r1')
    await pick(['bob', 'cam'])
    await userEvent.click(screen.getByRole('button', { name: 'Share read-only' }))
    const told = await screen.findByRole('list', { name: 'What was sent' })
    expect(within(told).getAllByRole('listitem').map((line) => line.textContent)).toEqual([
      'Shared October with bob',
      'cam: no active account has that username',
    ])
    expect(changes(sent)).toEqual([
      { method: 'POST', path: '/api/v1/runs/r1/shares', csrf: 'the-csrf', body: { grantee_username: 'bob' } },
      { method: 'POST', path: '/api/v1/runs/r1/shares', csrf: 'the-csrf', body: { grantee_username: 'cam' } },
    ])
    const picker = within(screen.getByRole('group', { name: 'Share with' }))
    expect(picker.getByText('1 chosen: cam')).toBeInTheDocument()
    expect(picker.getByRole('checkbox', { name: 'cam' })).toBeChecked()
    expect(picker.getByRole('checkbox', { name: 'bob' })).not.toBeChecked()
  })

  it('gives a copy of the chosen version to each user picked', async () => {
    const { sent } = renderAt(
      '/share',
      routes({ 'POST /api/v1/strategies/s1/copy': json({ strategy_id: 's8', version: 1 }, 201) }),
    )
    await userEvent.click(await screen.findByRole('radio', { name: 'A strategy' }))
    await userEvent.selectOptions(screen.getByLabelText('Strategy'), 's1')
    expect(screen.getByLabelText('Version')).toHaveValue('2')
    await userEvent.selectOptions(screen.getByLabelText('Version'), '1')
    expect(screen.getByRole('button', { name: 'Give a copy' })).toBeDisabled()
    await pick(['dee', 'bob'])
    await userEvent.click(screen.getByRole('button', { name: 'Give a copy' }))
    const told = await screen.findByRole('list', { name: 'What was sent' })
    expect(within(told).getAllByRole('listitem').map((line) => line.textContent)).toEqual([
      'dee has a copy of straddle, version 1',
      'bob has a copy of straddle, version 1',
    ])
    expect(changes(sent).map((change) => change.body)).toEqual([
      { grantee_username: 'dee', version: 1 },
      { grantee_username: 'bob', version: 1 },
    ])
    expect(within(await screen.findByRole('group', { name: 'Share with' })).getByText('Nobody chosen')).toBeInTheDocument()
  })

  it("lists what was shared and given, with whom and when, and stops a run's share after asking", async () => {
    let items = GIVEN
    const { sent } = renderAt(
      '/share',
      routes({
        [GIVEN_PATH]: () => Response.json(page(items)),
        'DELETE /api/v1/runs/r1/shares/u2': () => {
          items = items.filter((item) => item.kind !== 'run')
          return new Response(null, { status: 204 })
        },
      }),
    )
    const table = await screen.findByRole('table', { name: 'What you shared and gave' })
    await within(table).findByText('October')
    expect(table).toHaveTextContent('Run, read-only')
    expect(table).toHaveTextContent('Copy of straddle, version 2')
    expect(table).toHaveTextContent('dee')
    expect(table).toHaveTextContent('2026-10-30 15:40')
    expect(within(table).getAllByRole('button').map((button) => button.textContent)).toEqual(['Stop sharing'])
    await userEvent.click(within(table).getByRole('button', { name: 'Stop sharing October with bob' }))
    await confirmChange('Stop sharing October with bob: they are told.')
    await waitFor(() => expect(within(table).queryByText('October')).not.toBeInTheDocument())
    expect(changes(sent)).toEqual([
      { method: 'DELETE', path: '/api/v1/runs/r1/shares/u2', csrf: 'the-csrf', body: undefined },
    ])
  })

  it('shows the admin every share and copy, filtered by user, and stops one naming both users', async () => {
    const theirs = [given('run', 'r9', 'November', { owner: BOB, receiver: GRACE })]
    const { sent } = renderAt(
      '/share',
      routes({
        'GET /api/v1/auth/me': me(),
        'GET /api/v1/admin/users?limit=500': json(page(ACCOUNTS)),
        [ALL_SHARES]: json(page([...theirs, ...GIVEN])),
        [`${ALL_SHARES}&user=u5`]: json(page(theirs)),
        'DELETE /api/v1/admin/shares/r9/u5': () => new Response(null, { status: 204 }),
      }),
    )
    const every = await screen.findByRole('table', { name: 'Every share and copy' })
    await within(every).findByText('November')
    expect(within(every).getAllByRole('row')).toHaveLength(4)
    await userEvent.selectOptions(screen.getByLabelText('Shared by or with'), 'u5')
    await waitFor(() => expect(within(every).getAllByRole('row')).toHaveLength(2))
    expect(every).toHaveTextContent('bob')
    await userEvent.click(within(every).getByRole('button', { name: 'Stop sharing November with grace' }))
    await confirmChange("Stop sharing bob's run November with grace: both are told.")
    await waitFor(() => expect(changes(sent)).toHaveLength(1))
    expect(changes(sent)[0]).toEqual({
      method: 'DELETE',
      path: '/api/v1/admin/shares/r9/u5',
      csrf: 'the-csrf',
      body: undefined,
    })
  })

  it('reads further pages of what was shared and given, and of every share and copy', async () => {
    const [run, copy] = GIVEN
    const theirs = given('run', 'r9', 'November', { owner: BOB, receiver: GRACE })
    renderAt(
      '/share',
      routes({
        'GET /api/v1/auth/me': me(),
        'GET /api/v1/admin/users?limit=500': json(page(ACCOUNTS)),
        [GIVEN_PATH]: json({ items: [run], next_cursor: 'g1', total: 2 }),
        [`${GIVEN_PATH}&cursor=g1`]: json({ items: [copy], next_cursor: null, total: 2 }),
        [ALL_SHARES]: json({ items: [theirs], next_cursor: 'a1', total: 3 }),
        [`${ALL_SHARES}&cursor=a1`]: json({ items: GIVEN, next_cursor: null, total: 3 }),
      }),
    )
    const mine = await screen.findByRole('table', { name: 'What you shared and gave' })
    const every = await screen.findByRole('table', { name: 'Every share and copy' })
    await within(mine).findByText('October')
    await within(every).findByText('November')
    expect(screen.getByText('1 of 2 shares and copies')).toBeInTheDocument()
    expect(screen.getByText('1 of 3 shares and copies')).toBeInTheDocument()
    const [mineMore, everyMore] = screen.getAllByRole('button', { name: 'Show more' })
    await userEvent.click(mineMore)
    await waitFor(() => expect(within(mine).getAllByRole('row')).toHaveLength(3))
    expect(mine).toHaveTextContent('Copy of straddle, version 2')
    expect(screen.getByText('2 of 2 shares and copies')).toBeInTheDocument()
    await userEvent.click(everyMore)
    await waitFor(() => expect(within(every).getAllByRole('row')).toHaveLength(4))
    expect(screen.queryByRole('button', { name: 'Show more' })).not.toBeInTheDocument()
  })

  it('shows a plain user no admin section', async () => {
    renderAt('/share', routes())
    await screen.findByRole('table', { name: 'What you shared and gave' })
    expect(screen.queryByRole('table', { name: 'Every share and copy' })).not.toBeInTheDocument()
    expect(await screen.findByText('Nothing shared or given yet')).toBeInTheDocument()
  })
})
