import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { straddle, toDocument } from '../../../src/builder/draft'
import { CATALOGUE } from '../../builder/catalogue'
import { renderAt, signedIn } from '../../support/routed'
import { changes, json } from '../admin/serve'

const STRATEGY = '/api/v1/strategies/s1'
const VALIDATE = '/api/v1/strategies/validate'
const DOCUMENT = { ...toDocument(straddle()), name: 'the delta sell' }
const DELTA = {
  ...DOCUMENT,
  legs: DOCUMENT.legs.map((each) => ({
    ...each,
    strike: { type: 'closest_delta', target: 0.25 },
    risk: { ...each.risk, stop_loss: { type: 'delta', value: 0.5 }, target: { type: 'delta', value: 0.05 } },
  })),
}
const UNREADABLE = { ...DOCUMENT, overall_risk: { ...DOCUMENT.overall_risk, hybrid_stop_loss: { mode: 'x' } } }

const DETAIL = {
  id: 's1',
  name: 'the delta sell',
  description: '',
  latest_version: 2,
  archived: false,
  created_ts: 0,
  updated_ts: 0,
  versions: [
    { version: 1, created_ts: Date.UTC(2026, 11, 17) },
    { version: 2, created_ts: Date.UTC(2026, 11, 18) },
  ],
  copied_from: null,
  owner_username: 'ann',
}

function stored(version: number, spec: unknown) {
  return json({ version, spec, schema_version: 1, created_ts: 0 })
}

function routes(spec: unknown, more = {}) {
  return {
    'GET /api/v1/auth/me': signedIn('user'),
    'GET /api/v1/market/underlyings': json(CATALOGUE),
    [`GET ${STRATEGY}`]: json(DETAIL),
    [`GET ${STRATEGY}/versions/2`]: stored(2, spec),
    [`POST ${STRATEGY}/versions`]: json({ version: 3 }, 201),
    [`GET ${STRATEGY}/versions/3`]: stored(3, spec),
    ...more,
  }
}

async function opened(spec: unknown, more = {}) {
  const rendered = renderAt('/strategies/s1', routes(spec, more))
  await screen.findByRole('heading', { name: 'the delta sell' })
  await screen.findByLabelText('The document as JSON')
  return rendered
}

function saved(sent: Parameters<typeof changes>[0]) {
  return changes(sent).filter((each) => each.path === `${STRATEGY}/versions`)
}

describe('a version whose legs stop and target on delta', () => {
  it('opens whole, in plain words, and edits in the form', async () => {
    const { sent, router } = await opened(DELTA)
    expect(screen.queryByText(/cannot show/)).not.toBeInTheDocument()
    expect(screen.getByText(/A stop at delta 0\.5 and a target at delta 0\.05 on each leg/)).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Edit as version 3' }))
    const leg = within(screen.getByRole('group', { name: 'Leg 1' }))
    await userEvent.click(leg.getByRole('button', { name: 'Stops, targets and re-entry' }))
    expect(leg.getByLabelText('Stop-loss')).toHaveValue('delta')
    expect(leg.getByLabelText('Stop-loss value')).toHaveValue('0.5')
    expect(leg.getByLabelText('Target')).toHaveValue('delta')
    expect(leg.queryByRole('group', { name: 'Protect profit' })).not.toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Save as new version' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/strategies/s1/v/3'))
    expect(saved(sent)).toEqual([{ method: 'POST', path: `${STRATEGY}/versions`, csrf: 'the-csrf', body: { spec: DELTA } }])
  })

  it('leaves a version on the premium unchanged through the form', async () => {
    const { sent, router } = await opened(DOCUMENT)
    await userEvent.click(screen.getByRole('button', { name: 'Edit as version 3' }))
    await userEvent.click(screen.getByRole('button', { name: 'Save as new version' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/strategies/s1/v/3'))
    expect(saved(sent).map((each) => each.body)).toEqual([{ spec: DOCUMENT }])
    expect(screen.queryByRole('button', { name: 'Edit as JSON' })).not.toBeInTheDocument()
  })
})

describe('a version the form cannot hold, edited as JSON', () => {
  it('offers its owner Edit as JSON, validates the text and saves it as the next version', async () => {
    const { sent, router } = await opened(UNREADABLE, { [`POST ${VALIDATE}`]: json({ valid: true, warnings: [] }) })
    expect(screen.queryByRole('button', { name: 'Edit as version 3' })).not.toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Edit as JSON' }))
    const text = screen.getByLabelText('The document to save')
    expect(JSON.parse((text as HTMLTextAreaElement).value)).toEqual(UNREADABLE)
    const edited = { ...UNREADABLE, name: 'edited by hand' }
    await userEvent.clear(text)
    await userEvent.click(text)
    await userEvent.paste(JSON.stringify(edited, null, 2))
    await userEvent.click(screen.getByRole('button', { name: 'Validate' }))
    expect(await screen.findByRole('status')).toHaveTextContent('The document is valid.')
    await userEvent.click(screen.getByRole('button', { name: 'Save as version 3' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/strategies/s1/v/3'))
    expect(changes(sent).map((each) => [each.path, each.body])).toEqual([
      [VALIDATE, { spec: edited }],
      [`${STRATEGY}/versions`, { spec: edited }],
    ])
  })

  it('says when the text is not JSON and sends nothing', async () => {
    const { sent } = await opened(UNREADABLE)
    await userEvent.click(screen.getByRole('button', { name: 'Edit as JSON' }))
    const text = screen.getByLabelText('The document to save')
    await userEvent.type(text, '{{')
    expect(screen.getByText(/^This is not JSON:/)).toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Save as version 3' })).toBeDisabled()
    expect(screen.getByRole('button', { name: 'Validate' })).toBeDisabled()
    expect(changes(sent)).toEqual([])
  })

  it('shows the refusal of a save and keeps the text', async () => {
    const refused = json({ error: { code: 'validation_failed', message: 'the strategy document is refused', details: [{ path: '/name', problem: 'E_TYPE', message: 'name is text' }] } }, 400)
    await opened(UNREADABLE, { [`POST ${STRATEGY}/versions`]: refused })
    await userEvent.click(screen.getByRole('button', { name: 'Edit as JSON' }))
    await userEvent.click(screen.getByRole('button', { name: 'Save as version 3' }))
    expect(await screen.findByRole('alert')).toHaveTextContent('/name: name is text')
    expect(JSON.parse((screen.getByLabelText('The document to save') as HTMLTextAreaElement).value)).toEqual(UNREADABLE)
  })

  it('throws the JSON draft away', async () => {
    await opened(UNREADABLE)
    await userEvent.click(screen.getByRole('button', { name: 'Edit as JSON' }))
    await userEvent.click(screen.getByRole('button', { name: 'Discard the draft' }))
    expect(screen.queryByLabelText('The document to save')).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Edit as JSON' })).toBeInTheDocument()
  })

  it('offers no edit to an admin reading another user strategy', async () => {
    await opened(UNREADABLE, {
      'GET /api/v1/auth/me': signedIn('admin'),
      [`GET ${STRATEGY}`]: json({ ...DETAIL, owner_username: 'ben' }),
      'GET /api/v1/strategies?archived=true&limit=500': json({ items: [], next_cursor: null, total: 0 }),
    })
    expect(await screen.findByText("Read only: ben's")).toBeInTheDocument()
    expect(screen.queryByRole('button', { name: 'Edit as JSON' })).not.toBeInTheDocument()
  })
})
