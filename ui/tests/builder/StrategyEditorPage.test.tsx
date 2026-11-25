import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { straddle, toDocument } from '../../src/builder/draft'
import { changes, json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { CATALOGUE } from './catalogue'
import { begin } from './form'

const VALIDATE = '/api/v1/strategies/validate'
const STRATEGIES = '/api/v1/strategies'

function preview() {
  return JSON.parse(screen.getByLabelText('The document as JSON').textContent ?? '{}')
}

async function more(name: string) {
  const section = within(screen.getByRole('group', { name }))
  await userEvent.click(section.getByRole('button', { name: /^More options/ }))
}

describe('the strategy builder', () => {
  it('starts with no underlying and no name, and asks for both before it checks or saves', async () => {
    renderAt('/strategies/new', { 'GET /api/v1/market/underlyings': json(CATALOGUE) })
    const [nifty] = await screen.findAllByRole('radio', { name: 'NIFTY' })
    const check = screen.getByRole('button', { name: 'Validate' })
    const save = screen.getByRole('button', { name: 'Save as version 1' })
    expect(nifty).not.toBeChecked()
    expect(screen.getByText('None chosen yet')).toBeInTheDocument()
    expect(screen.getByLabelText('Name')).toHaveValue('')
    expect(preview()).toMatchObject({ name: '', underlying: { name: '' } })
    expect(screen.getByText(/on an underlying not chosen yet at 09:20/)).toBeInTheDocument()
    expect(screen.getByText('Choose an underlying and give the strategy a name to check and save it.')).toBeInTheDocument()
    expect(check).toBeDisabled()
    expect(save).toBeDisabled()
    await userEvent.click(nifty)
    expect(screen.getByText('Chosen: NIFTY')).toBeInTheDocument()
    expect(screen.getByText('Give the strategy a name to check and save it.')).toBeInTheDocument()
    expect(save).toBeDisabled()
    await userEvent.type(screen.getByLabelText('Name'), ' ')
    expect(save).toBeDisabled()
    await userEvent.type(screen.getByLabelText('Name'), 'wings')
    expect(check).toBeEnabled()
    expect(save).toBeEnabled()
    expect(screen.queryByText(/to check and save it/)).not.toBeInTheDocument()
  })

  it('validates the straddle it starts from and lists the warnings', async () => {
    const { sent } = renderAt('/strategies/new', {
      'GET /api/v1/market/underlyings': json(CATALOGUE),
      [`POST ${VALIDATE}`]: json({
        valid: true,
        warnings: [{ code: 'W_SLIPPAGE_UNSET', path: '/slippage/pct_of_premium', message: 'the slippage percentage is unset' }],
      }),
    })
    await begin()
    await userEvent.click(screen.getByRole('button', { name: 'Validate' }))
    expect(await screen.findByRole('status')).toHaveTextContent('W_SLIPPAGE_UNSET: the slippage percentage is unset')
    expect(changes(sent)).toEqual([
      { method: 'POST', path: VALIDATE, csrf: 'the-csrf', body: { spec: toDocument(straddle()) } },
    ])
  })

  it('switches the entry between a time and a range, and a waiting leg switches it to a range', async () => {
    renderAt('/strategies/new', { 'GET /api/v1/market/underlyings': json(CATALOGUE) })
    await begin()
    expect(preview().timing.entry).toEqual({ at: '09:20:00' })
    await userEvent.click(screen.getByRole('radio', { name: 'Within a range' }))
    expect(preview().timing.entry).toEqual({ between: ['09:20:00', '09:30:00'] })
    await userEvent.click(screen.getByRole('radio', { name: 'At a time' }))
    const first = screen.getByRole('group', { name: 'Leg 1' })
    await userEvent.selectOptions(within(first).getByLabelText('Momentum'), 'pct_up')
    await userEvent.type(within(first).getByLabelText('Momentum value'), '10')
    expect(preview().timing.entry).toEqual({ between: ['09:20:00', '09:30:00'] })
    expect(preview().legs[0].momentum).toEqual({ type: 'pct_up', value: 10 })
  })

  it('writes every field of the form into the document', async () => {
    renderAt('/strategies/new', { 'GET /api/v1/market/underlyings': json(CATALOGUE) })
    await begin()
    const typeInto = async (label: string, text: string, scope: Pick<typeof screen, 'getByLabelText'> = screen) => {
      const field = scope.getByLabelText(label)
      await userEvent.clear(field)
      await userEvent.type(field, text)
    }
    for (const name of ['Timing', 'Exits and risk', 'Execution']) {
      await more(name)
    }
    await typeInto('Description', 'two legs')
    fireEvent.change(screen.getByLabelText('Enters at'), { target: { value: '09:25:00' } })
    fireEvent.change(screen.getByLabelText('Exit time'), { target: { value: '15:00:00' } })
    fireEvent.change(screen.getByLabelText('No re-entry after'), { target: { value: '14:00:00' } })
    await userEvent.click(within(screen.getByRole('group', { name: 'DTE' })).getByLabelText('6'))
    await userEvent.click(within(screen.getByRole('group', { name: 'Weekdays' })).getByLabelText('fri'))
    await userEvent.selectOptions(screen.getByLabelText('VIX'), 'above')
    await typeInto('India VIX', '15.5')
    await userEvent.selectOptions(screen.getByLabelText('VIX read at'), 'day_open')
    await typeInto('Overall stop-loss, ₹ of MTM loss', '5000')
    await userEvent.selectOptions(screen.getByLabelText("A leg's stop or target squares off"), 'complete')
    await typeInto('Slippage, % of premium', '0.25')
    await userEvent.selectOptions(screen.getByLabelText('Strikes chosen by'), 'mid')
    await userEvent.selectOptions(screen.getByLabelText('A leg that cannot be resolved'), 'skip_leg')
    const leg = within(screen.getByRole('group', { name: 'Leg 2' }))
    await userEvent.click(leg.getByRole('button', { name: 'Stops, targets and re-entry' }))
    await userEvent.selectOptions(leg.getByLabelText('Action'), 'buy')
    await userEvent.selectOptions(leg.getByLabelText('Option'), 'CE')
    await typeInto('Lots', '2', leg)
    await userEvent.selectOptions(leg.getByLabelText('Strike'), 'OTM')
    await typeInto('Strikes away', '2', leg)
    await userEvent.selectOptions(leg.getByLabelText('Stop-loss'), 'points')
    await typeInto('Stop-loss value', '20', leg)
    await userEvent.selectOptions(leg.getByLabelText('Target'), 'pct')
    await typeInto('Target value', '50', leg)
    await userEvent.selectOptions(leg.getByLabelText('Checked on'), 'touch')
    await userEvent.selectOptions(leg.getByLabelText('Re-entry'), 're_cost')
    await typeInto('Re-entries at cost', '2', leg)
    const first = within(screen.getByRole('group', { name: 'Leg 1' }))
    await userEvent.selectOptions(first.getByLabelText('Strike'), 'exact')
    await typeInto('Strike, ₹', '25000', first)
    const base = straddle()
    const expected = toDocument({
      ...base,
      description: 'two legs',
      at: '09:25:00',
      exitTime: '15:00:00',
      noReentryAfter: '14:00:00',
      dte: [0, 1, 2, 3, 4, 5],
      weekdays: ['mon', 'tue', 'wed', 'thu'],
      vixOp: 'above',
      vixValue: '15.5',
      vixAt: 'day_open',
      overallStop: '5000',
      squareOff: 'complete',
      slippage: '0.25',
      selectionPrice: 'mid',
      onUnresolved: 'skip_leg',
      legs: [
        { ...base.legs[0], strike: 'exact', strikeRupees: '25000' },
        {
          ...base.legs[1],
          action: 'buy',
          side: 'CE',
          lots: '2',
          strike: 'OTM',
          steps: '2',
          stopKind: 'points',
          stopValue: '20',
          targetKind: 'pct',
          targetValue: '50',
          checkOn: 'touch',
          reentryKind: 're_cost',
          reentries: '2',
        },
      ],
    })
    expect(preview()).toEqual(expected)
    await userEvent.click(screen.getByRole('button', { name: 'Expiry day only' }))
    expect(preview().filters.dte).toEqual([0])
  })

  it('writes every DTE as null, joins further DTEs to the chips, and its shortcuts write their lists', async () => {
    renderAt('/strategies/new', { 'GET /api/v1/market/underlyings': json(CATALOGUE) })
    await begin()
    expect(screen.queryByLabelText('Every DTE')).toBeInTheDocument()
    await more('Filters')
    const chips = within(screen.getByRole('group', { name: 'DTE' }))
    const further = () => screen.getByLabelText('Further DTEs, 7 to 40')
    expect(chips.getAllByRole('checkbox').map((box) => (box as HTMLInputElement).checked)).toEqual(Array(7).fill(true))
    await userEvent.click(chips.getByLabelText('6'))
    await userEvent.type(further(), '28, 7')
    expect(preview().filters.dte).toEqual([0, 1, 2, 3, 4, 5, 7, 28])
    await userEvent.click(screen.getByLabelText('Every DTE'))
    expect(preview().filters.dte).toBeNull()
    expect(chips.getByLabelText('0')).toBeDisabled()
    expect(further()).toBeDisabled()
    await userEvent.click(screen.getByLabelText('Every DTE'))
    expect(preview().filters.dte).toEqual([0, 1, 2, 3, 4, 5, 7, 28])
    await userEvent.click(screen.getByRole('button', { name: '0–6' }))
    expect(preview().filters.dte).toEqual([0, 1, 2, 3, 4, 5, 6])
    expect(further()).toHaveValue('')
    await userEvent.type(further(), '14')
    await userEvent.click(screen.getByRole('button', { name: 'Expiry day only' }))
    expect(preview().filters.dte).toEqual([0])
    expect(further()).toHaveValue('')
  })

  it('writes the excluded dates typed, and names one that is no date without dropping it', async () => {
    renderAt('/strategies/new', { 'GET /api/v1/market/underlyings': json(CATALOGUE) })
    await begin()
    expect(preview().filters.excluded_dates).toBeNull()
    await more('Filters')
    await userEvent.type(screen.getByLabelText('Excluded dates'), '2026-08-15, 2026-01-26 2026-02-30')
    expect(preview().filters.excluded_dates).toEqual(['2026-01-26', '2026-02-30', '2026-08-15'])
    expect(screen.queryByText('Not a date: 2026-02-30. Write each as YYYY-MM-DD.')).toBeInTheDocument()
    await userEvent.clear(screen.getByLabelText('Excluded dates'))
    expect(preview().filters.excluded_dates).toBeNull()
    expect(screen.queryByText(/Not a date/)).not.toBeInTheDocument()
  })

  it("marks the section each refused path belongs to and shows the server's message", async () => {
    renderAt('/strategies/new', {
      'GET /api/v1/market/underlyings': json(CATALOGUE),
      [`POST ${VALIDATE}`]: json(
        {
          error: {
            code: 'validation_failed',
            message: 'the strategy document is refused',
            details: [{ path: '/timing/entry', problem: 'E_ENTRY_WINDOW', message: 'a waiting entry needs a range' }],
          },
        },
        400,
      ),
    })
    await begin()
    await userEvent.click(screen.getByRole('button', { name: 'Validate' }))
    const timing = await screen.findByRole('list', { name: 'Timing: problems' })
    expect(timing).toHaveTextContent('/timing/entry: a waiting entry needs a range')
    expect(screen.getByRole('alert')).toHaveTextContent('the strategy document is refused')
    expect(screen.queryByRole('list', { name: 'Legs: problems' })).not.toBeInTheDocument()
  })

  it('drops a refused save once the form changes', async () => {
    const message = 'a strategy of yours is named wings'
    renderAt('/strategies/new', {
      'GET /api/v1/market/underlyings': json(CATALOGUE),
      [`POST ${STRATEGIES}`]: json({ error: { code: 'conflict', message } }, 409),
    })
    await begin()
    await userEvent.click(screen.getByRole('button', { name: 'Save as version 1' }))
    expect(await screen.findByRole('alert')).toHaveTextContent(message)
    await userEvent.clear(screen.getByLabelText('Name'))
    expect(screen.queryByRole('alert')).not.toBeInTheDocument()
    expect(screen.getByText('Give the strategy a name to check and save it.')).toBeInTheDocument()
  })

  it('saves the document as version 1 with its name and goes to its run setup', async () => {
    const { sent, router } = renderAt('/strategies/new', {
      'GET /api/v1/market/underlyings': json(CATALOGUE),
      [`POST ${STRATEGIES}`]: json({ id: 's1', version: 1 }, 201),
    })
    await begin()
    const name = screen.getByLabelText('Name')
    await userEvent.clear(name)
    await userEvent.type(name, 'my straddle')
    await userEvent.type(screen.getByLabelText('Slippage, % of premium'), '0.5')
    await userEvent.click(screen.getByRole('button', { name: 'Add a leg' }))
    expect(preview().legs).toHaveLength(3)
    await userEvent.click(screen.getByRole('button', { name: 'Remove leg 3' }))
    await userEvent.click(screen.getByRole('button', { name: 'Save as version 1' }))
    await waitFor(() => expect(router.state.location.pathname).toBe('/runs/new'))
    expect(router.state.location.search).toEqual({ strategy: 's1', version: 1 })
    const spec = { ...toDocument({ ...straddle(), name: 'my straddle', slippage: '0.5' }) }
    expect(changes(sent)).toEqual([
      { method: 'POST', path: STRATEGIES, csrf: 'the-csrf', body: { name: 'my straddle', description: '', spec } },
    ])
  })
})
