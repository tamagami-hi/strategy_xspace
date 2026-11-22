import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { changes, json } from '../pages/admin/serve'
import { VALIDATE, more, open, preview, section, type } from './form'

describe('the Basics and instrument section', () => {
  it('writes a stock as a symbol, and its legs offer only what the stock has', async () => {
    await open()
    const first = () => within(screen.getByRole('group', { name: 'Leg 1' }))
    expect(first().getAllByRole('option', { name: /^(option|future|equity)/ }).map((each) => each.textContent)).toEqual(['option'])
    await userEvent.click(screen.getByRole('radio', { name: 'RELIANCE' }))
    expect(preview().underlying).toEqual({ type: 'stock', symbol: 'RELIANCE' })
    expect(first().getByText('RELIANCE has no options: choose what this leg trades.')).toBeInTheDocument()
    await userEvent.selectOptions(first().getByLabelText('Instrument'), 'future')
    expect(preview().legs[0]).toMatchObject({ instrument: { type: 'future', slot: 'current' }, strike: null })
    expect(first().queryByLabelText('Strike')).not.toBeInTheDocument()
    expect(first().queryByLabelText('Option')).not.toBeInTheDocument()
    await userEvent.selectOptions(first().getByLabelText('Future'), 'far')
    expect(preview().legs[0].instrument).toEqual({ type: 'future', slot: 'far' })
    expect(first().queryByText(/has no options/)).not.toBeInTheDocument()
  })

  it("shows a warning from validation on this section, in the catalogue's words", async () => {
    await open({
      [`POST ${VALIDATE}`]: json({
        valid: true,
        warnings: [{ code: 'W_NOT_BACKTESTABLE', path: '/underlying', message: 'no_lot_size: no lot size applies' }],
      }),
    })
    await userEvent.click(screen.getByRole('button', { name: 'Validate' }))
    const warnings = await screen.findByRole('list', { name: 'Basics and instrument: warnings' })
    expect(warnings).toHaveTextContent('W_NOT_BACKTESTABLE: no_lot_size: no lot size applies')
    expect(screen.getByRole('group', { name: 'Basics and instrument' })).toHaveAttribute('aria-invalid', 'false')
  })
})

describe('the Timing section', () => {
  it('hides the exit time for BTST and positional, whose exits are their own', async () => {
    await open()
    const timing = section('Timing')
    expect(timing.getByLabelText('Exit time')).toBeInTheDocument()
    await userEvent.selectOptions(timing.getByLabelText('Strategy type'), 'btst')
    expect(timing.queryByLabelText('Exit time')).not.toBeInTheDocument()
    fireEvent.change(timing.getByLabelText('Exit next day at'), { target: { value: '09:20:00' } })
    expect(preview().strategy_type).toEqual({ type: 'btst', exit_next_day_at: '09:20:00' })
    expect(preview().timing.exit_time).toBeNull()
    await userEvent.selectOptions(timing.getByLabelText('Strategy type'), 'positional')
    await type(timing.getByLabelText('Entry DTE'), '4')
    await type(timing.getByLabelText('Exit DTE'), '0')
    fireEvent.change(timing.getByLabelText('Exits at'), { target: { value: '15:15:00' } })
    expect(preview().strategy_type).toEqual({ type: 'positional', entry_dte: 4, exit_dte: 0, exit_at: '15:15:00' })
    await userEvent.selectOptions(timing.getByLabelText('Strategy type'), 'intraday')
    expect(preview().timing.exit_time).toBe('15:15:00')
  })

  it('writes the strategy session', async () => {
    await open()
    fireEvent.change(section('Timing').getByLabelText('Session starts'), { target: { value: '09:30:00' } })
    fireEvent.change(section('Timing').getByLabelText('Session ends'), { target: { value: '15:00:00' } })
    expect(preview().session).toEqual({ start: '09:30:00', end: '15:00:00' })
  })

  it('shows E_ENTRY_WINDOW on "at a time" when the entry waits, and choosing a wait switches to a range', async () => {
    await open()
    await userEvent.click(screen.getByRole('radio', { name: 'Overall momentum' }))
    expect(preview().timing.entry).toEqual({ between: ['09:20:00', '09:30:00'] })
    expect(section('Timing').queryByText(/E_ENTRY_WINDOW/)).not.toBeInTheDocument()
    await userEvent.click(screen.getByRole('radio', { name: 'At a time' }))
    expect(section('Timing').getByText('E_ENTRY_WINDOW: an entry that waits needs a range.')).toBeInTheDocument()
  })
})

describe('the Filters section', () => {
  it('says an intraday strategy keeps them as its base view, and another runs them inside the test', async () => {
    await open()
    expect(section('Filters').getByText("The run's base view.")).toBeVisible()
    const rest = section('Filters').getByText('Applied after the run, and changeable on its results without running it again.')
    expect(rest).not.toBeVisible()
    await userEvent.click(section('Filters').getByRole('button', { name: 'More about when the filters apply' }))
    expect(rest).toBeVisible()
    await userEvent.selectOptions(section('Timing').getByLabelText('Strategy type'), 'btst')
    expect(section('Filters').getByText('Applied inside the run.')).toBeVisible()
    expect(section('Filters').getByText('Changing them means a new version and a new run.')).toBeVisible()
  })

  it('writes the regime labels kept', async () => {
    await open()
    await more('Filters')
    const buckets = within(screen.getByRole('group', { name: 'VIX bucket' }))
    await userEvent.click(buckets.getByLabelText('low'))
    await userEvent.click(buckets.getByLabelText('mid'))
    await userEvent.click(within(screen.getByRole('group', { name: 'Trend' })).getByLabelText('up'))
    expect(preview().filters.regimes).toEqual({ vix_bucket: ['low', 'mid'], trend: ['up'] })
  })
})

describe('the Entry section', () => {
  it('writes simple momentum on a leg as at_time and clears it again on immediate', async () => {
    await open()
    await userEvent.click(screen.getByRole('radio', { name: 'Simple momentum on a leg' }))
    expect(preview().timing.entry).toEqual({ between: ['09:20:00', '09:30:00'] })
    expect(preview().entry).toEqual({ type: 'at_time' })
    const first = within(screen.getByRole('group', { name: 'Leg 1' }))
    await userEvent.selectOptions(first.getByLabelText('Momentum'), 'pct_up')
    await type(first.getByLabelText('Momentum value'), '10')
    await userEvent.click(screen.getByRole('radio', { name: 'Immediate at the entry time' }))
    expect(preview().legs[0].momentum).toBeNull()
  })

  it('a leg given momentum selects simple momentum', async () => {
    await open()
    const first = within(screen.getByRole('group', { name: 'Leg 1' }))
    await userEvent.selectOptions(first.getByLabelText('Momentum'), 'pct_down')
    expect(screen.getByRole('radio', { name: 'Simple momentum on a leg' })).toBeChecked()
  })

  it('writes overall momentum', async () => {
    await open()
    await userEvent.click(screen.getByRole('radio', { name: 'Overall momentum' }))
    const entry = section('Entry')
    await userEvent.selectOptions(entry.getByLabelText('Combined premium moves'), 'points_up')
    await type(entry.getByLabelText('By, ₹'), '20')
    expect(preview().entry).toEqual({ type: 'overall_momentum', on: 'combined_premium', move: 'points_up', value_paise: 2000 })
  })

  it('writes a range breakout with its window, side, buffer and the legs each side opens', async () => {
    await open()
    await userEvent.click(screen.getByRole('radio', { name: 'Range breakout' }))
    const entry = section('Entry')
    fireEvent.change(entry.getByLabelText('Range starts'), { target: { value: '09:15:00' } })
    fireEvent.change(entry.getByLabelText('Range ends'), { target: { value: '09:30:00' } })
    await userEvent.selectOptions(entry.getByLabelText('Breakout counts on'), 'high')
    await more('Entry')
    await userEvent.selectOptions(entry.getByLabelText('Buffer'), 'points')
    await type(entry.getByLabelText('Buffer value'), '5')
    await userEvent.click(within(screen.getByRole('group', { name: 'On high, opens' })).getByLabelText('ce_short'))
    await userEvent.click(within(screen.getByRole('group', { name: 'On low, opens' })).getByLabelText('pe_short'))
    await userEvent.click(entry.getByLabelText('Stop at the opposite end of the range'))
    expect(preview().entry).toMatchObject({
      range_start: '09:15:00',
      range_end: '09:30:00',
      breakout: 'high',
      buffer: { type: 'points', value_paise: 500 },
      on_high: { open: ['ce_short'] },
      on_low: { open: ['pe_short'] },
      stop_loss_at_range: 'opposite_end',
    })
  })

  it('validates an expression once as typing pauses, and shows what the server says beside it', async () => {
    const { sent } = await open({
      [`POST ${VALIDATE}`]: json(
        {
          error: {
            code: 'validation_failed',
            message: 'the strategy document is refused',
            details: [{ path: '/entry/expr', problem: 'E_EXPR_PARSE', message: 'at 7: expected a value' }],
          },
        },
        400,
      ),
    })
    await userEvent.click(screen.getByRole('radio', { name: 'An expression' }))
    await userEvent.type(section('Entry').getByLabelText('Expression'), 'spot >')
    const problems = await screen.findByRole('list', { name: 'Expression: problems' }, { timeout: 2000 })
    expect(problems).toHaveTextContent('at 7: expected a value')
    expect(changes(sent)).toHaveLength(1)
    expect(changes(sent)[0]).toMatchObject({ path: VALIDATE, body: { spec: { entry: { type: 'condition', expr: 'spot >' } } } })
  })

  it('says so when the expression holds no problem', async () => {
    await open({ [`POST ${VALIDATE}`]: json({ valid: true, warnings: [] }) })
    await userEvent.click(screen.getByRole('radio', { name: 'An expression' }))
    await userEvent.type(section('Entry').getByLabelText('Expression'), 'spot > 25000')
    await waitFor(() => expect(section('Entry').getByText('No problem in the expression.')).toBeInTheDocument(), { timeout: 2000 })
    await userEvent.clear(section('Entry').getByLabelText('Expression'))
    await waitFor(() => expect(section('Entry').queryByText('No problem in the expression.')).not.toBeInTheDocument())
  })

  it('adds and removes an exit condition', async () => {
    await open()
    await userEvent.click(screen.getByRole('button', { name: 'Add an exit condition' }))
    await userEvent.type(section('Exits and risk').getByLabelText('Exit condition 1'), 'mtm < 0')
    expect(preview().exit_conditions).toEqual([{ expr: 'mtm < 0', exit: 'all' }])
    await userEvent.click(screen.getByRole('button', { name: 'Remove exit condition 1' }))
    expect(preview().exit_conditions).toEqual([])
  })
})
