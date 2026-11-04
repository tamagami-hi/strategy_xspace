import { fireEvent, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { changes, json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { CATALOGUE } from './catalogue'

const VALIDATE = '/api/v1/strategies/validate'
const ROUTES = { 'GET /api/v1/market/underlyings': json(CATALOGUE) }

function preview() {
  return JSON.parse(screen.getByLabelText('The document as JSON').textContent ?? '{}')
}

function section(name: string) {
  return within(screen.getByRole('group', { name }))
}

async function open(routes = {}) {
  const rendered = renderAt('/strategies/new', { ...ROUTES, ...routes })
  await screen.findAllByRole('radio', { name: 'NIFTY' })
  return rendered
}

async function type(field: HTMLElement, text: string) {
  await userEvent.clear(field)
  await userEvent.type(field, text)
}

describe('the Instrument section', () => {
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
    const warnings = await screen.findByRole('list', { name: 'Instrument: warnings' })
    expect(warnings).toHaveTextContent('W_NOT_BACKTESTABLE: no_lot_size: no lot size applies')
    expect(screen.getByRole('group', { name: 'Instrument' })).toHaveAttribute('aria-invalid', 'false')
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
    expect(section('Filters').getByText(/applied after the run, and changeable on its results/)).toBeInTheDocument()
    await userEvent.selectOptions(section('Timing').getByLabelText('Strategy type'), 'btst')
    expect(section('Filters').getByText(/inside the run: changing them means a new version and a new run/)).toBeInTheDocument()
  })

  it('writes the regime labels kept', async () => {
    await open()
    const buckets = within(screen.getByRole('group', { name: 'VIX bucket' }))
    await userEvent.click(buckets.getByLabelText('low'))
    await userEvent.click(buckets.getByLabelText('mid'))
    await userEvent.click(within(screen.getByRole('group', { name: 'Trend' })).getByLabelText('up'))
    expect(preview().filters.regimes).toEqual({ vix_bucket: ['low', 'mid'], trend: ['up'] })
  })
})

describe('the Entry condition section', () => {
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
    const entry = section('Entry condition')
    await userEvent.selectOptions(entry.getByLabelText('Combined premium moves'), 'points_up')
    await type(entry.getByLabelText('By, ₹'), '20')
    expect(preview().entry).toEqual({ type: 'overall_momentum', on: 'combined_premium', move: 'points_up', value_paise: 2000 })
  })

  it('writes a range breakout with its window, side, buffer and the legs each side opens', async () => {
    await open()
    await userEvent.click(screen.getByRole('radio', { name: 'Range breakout' }))
    const entry = section('Entry condition')
    fireEvent.change(entry.getByLabelText('Range starts'), { target: { value: '09:15:00' } })
    fireEvent.change(entry.getByLabelText('Range ends'), { target: { value: '09:30:00' } })
    await userEvent.selectOptions(entry.getByLabelText('Breakout counts on'), 'high')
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
    await userEvent.type(section('Entry condition').getByLabelText('Expression'), 'spot >')
    const problems = await screen.findByRole('list', { name: 'Expression: problems' }, { timeout: 2000 })
    expect(problems).toHaveTextContent('at 7: expected a value')
    expect(changes(sent)).toHaveLength(1)
    expect(changes(sent)[0]).toMatchObject({ path: VALIDATE, body: { spec: { entry: { type: 'condition', expr: 'spot >' } } } })
  })

  it('says so when the expression holds no problem', async () => {
    await open({ [`POST ${VALIDATE}`]: json({ valid: true, warnings: [] }) })
    await userEvent.click(screen.getByRole('radio', { name: 'An expression' }))
    await userEvent.type(section('Entry condition').getByLabelText('Expression'), 'spot > 25000')
    await waitFor(() => expect(section('Entry condition').getByText('No problem in the expression.')).toBeInTheDocument(), { timeout: 2000 })
    await userEvent.clear(section('Entry condition').getByLabelText('Expression'))
    await waitFor(() => expect(section('Entry condition').queryByText('No problem in the expression.')).not.toBeInTheDocument())
  })

  it('adds and removes an exit condition', async () => {
    await open()
    await userEvent.click(screen.getByRole('button', { name: 'Add an exit condition' }))
    await userEvent.type(section('Entry condition').getByLabelText('Exit condition 1'), 'mtm < 0')
    expect(preview().exit_conditions).toEqual([{ expr: 'mtm < 0', exit: 'all' }])
    await userEvent.click(screen.getByRole('button', { name: 'Remove exit condition 1' }))
    expect(preview().exit_conditions).toEqual([])
  })
})

describe('the Legs section', () => {
  it('offers every strike rule and writes each from its own fields', async () => {
    await open()
    const first = within(screen.getByRole('group', { name: 'Leg 1' }))
    expect(within(first.getByLabelText('Strike')).getAllByRole('option').map((each) => (each as HTMLOptionElement).value)).toEqual([
      'ATM',
      'offset',
      'ITM',
      'OTM',
      'premium_range',
      'closest_premium',
      'premium_gte',
      'premium_lte',
      'straddle_width',
      'closest_delta',
      'delta_range',
      'exact',
    ])
    await userEvent.selectOptions(first.getByLabelText('Strike'), 'offset')
    await type(first.getByLabelText('Strikes from ATM'), '-2')
    expect(preview().legs[0].strike).toEqual({ type: 'strike_type', selection: 'ITM2' })
    await userEvent.selectOptions(first.getByLabelText('Strike'), 'premium_range')
    await type(first.getByLabelText('Premium from, ₹'), '90')
    await type(first.getByLabelText('Premium to, ₹'), '110')
    expect(preview().legs[0].strike).toEqual({ type: 'premium_range', lower_paise: 9000, upper_paise: 11000 })
    await userEvent.selectOptions(first.getByLabelText('Strike'), 'closest_premium')
    await type(first.getByLabelText('Premium, ₹'), '102')
    expect(preview().legs[0].strike).toEqual({ type: 'closest_premium', target_paise: 10200 })
    await userEvent.selectOptions(first.getByLabelText('Strike'), 'straddle_width')
    await type(first.getByLabelText('Width multiplier'), '0.5')
    await userEvent.selectOptions(first.getByLabelText('Direction'), 'down')
    expect(preview().legs[0].strike).toEqual({ type: 'straddle_width', multiplier: 0.5, direction: 'down' })
    await userEvent.selectOptions(first.getByLabelText('Strike'), 'closest_delta')
    await type(first.getByLabelText('Delta'), '0.25')
    expect(preview().legs[0].strike).toEqual({ type: 'closest_delta', target: 0.25 })
    await userEvent.selectOptions(first.getByLabelText('Strike'), 'delta_range')
    await type(first.getByLabelText('Delta from'), '0.2')
    await type(first.getByLabelText('Delta to'), '0.3')
    expect(preview().legs[0].strike).toEqual({ type: 'delta_range', lower: 0.2, upper: 0.3 })
  })

  it('writes trailing, lock-and-trail and the re-entry kind', async () => {
    await open()
    const first = within(screen.getByRole('group', { name: 'Leg 1' }))
    await userEvent.selectOptions(first.getByLabelText('Trailing'), 'pct')
    await type(first.getByLabelText('For every move of'), '10')
    await userEvent.selectOptions(first.getByLabelText('Stop moves in'), 'points')
    await type(first.getByLabelText('Stop moves by'), '5')
    await type(first.getByLabelText('Trailing starts after'), '30m')
    await type(first.getByLabelText('Lock at, ₹'), '20')
    await type(first.getByLabelText('Lock profit, ₹'), '5')
    await type(first.getByLabelText('Then every, ₹'), '10')
    await type(first.getByLabelText('Trail by, ₹'), '5')
    await userEvent.selectOptions(first.getByLabelText('Re-entry'), 're_momentum')
    await userEvent.selectOptions(first.getByLabelText('Re-enters after'), 'both')
    await type(first.getByLabelText('Re-entries on momentum'), '2')
    const leg = preview().legs[0]
    expect(leg.risk.trailing).toEqual({ x: { type: 'pct', value: 10 }, y: { type: 'points', value_paise: 500 } })
    expect(leg.risk.timed_trailing).toEqual({ start_after: '30m' })
    expect(leg.risk.lock_and_trail).toEqual({ lock_at_paise: 2000, lock_profit_paise: 500, trail_every_paise: 1000, trail_by_paise: 500 })
    expect(leg.reentry).toEqual({ on: 'both', type: 're_momentum', max_count: 2 })
  })

  it('adds a lazy leg, links it, and a removed lazy leg takes its links with it', async () => {
    await open()
    await userEvent.click(screen.getByRole('button', { name: 'Add a lazy leg' }))
    expect(preview().lazy_legs.map((each: { id: string }) => each.id)).toEqual(['lazy_3'])
    const first = within(screen.getByRole('group', { name: 'Leg 1' }))
    await userEvent.click(within(first.getByRole('group', { name: 'On stop-loss, opens' })).getByLabelText('lazy_3'))
    await userEvent.click(within(first.getByRole('group', { name: 'On target, opens' })).getByLabelText('lazy_3'))
    expect(preview().legs[0].on_stop_loss).toEqual({ open_lazy: ['lazy_3'] })
    expect(preview().legs[0].on_target).toEqual({ open_lazy: ['lazy_3'] })
    await userEvent.click(screen.getByRole('button', { name: 'Remove lazy leg 1' }))
    expect(preview().lazy_legs).toEqual([])
    expect(preview().legs[0].on_stop_loss).toEqual({ open_lazy: [] })
  })

  it('never gives a new leg an id another leg holds', async () => {
    await open()
    await userEvent.click(screen.getByRole('button', { name: 'Add a leg' }))
    await userEvent.click(screen.getByRole('button', { name: 'Add a leg' }))
    await userEvent.click(screen.getByRole('button', { name: 'Remove leg 3' }))
    await userEvent.click(screen.getByRole('button', { name: 'Add a leg' }))
    const ids = preview().legs.map((each: { id: string }) => each.id)
    expect(new Set(ids).size).toBe(ids.length)
  })
})

describe('the Overall section', () => {
  it('writes the stop and target in the units chosen, trailing, lock-and-trail and the daily limits', async () => {
    await open()
    const overall = section('Overall')
    await userEvent.selectOptions(overall.getByLabelText('Overall stop-loss in'), 'premium_pct')
    await type(overall.getByLabelText('Overall stop-loss, % of combined premium'), '40')
    await userEvent.selectOptions(overall.getByLabelText('Overall target'), 'mtm')
    await type(overall.getByLabelText('Overall target, ₹ of MTM profit'), '3000')
    await type(overall.getByLabelText('MTM trail: for every, ₹'), '1000')
    await type(overall.getByLabelText('MTM trail: stop moves by, ₹'), '500')
    await type(overall.getByLabelText('MTM lock at, ₹'), '3000')
    await type(overall.getByLabelText('MTM lock profit, ₹'), '1000')
    await type(overall.getByLabelText('MTM then every, ₹'), '500')
    await type(overall.getByLabelText('MTM trail by, ₹'), '250')
    await type(overall.getByLabelText('Daily max loss, ₹'), '8000')
    await type(overall.getByLabelText('Daily max profit, ₹'), '9000')
    await userEvent.selectOptions(overall.getByLabelText('Trail to breakeven'), 'sl_legs_only')
    await userEvent.selectOptions(overall.getByLabelText('Overall re-entry'), 're_asap')
    await type(overall.getByLabelText('Overall re-entries'), '1')
    const made = preview()
    expect(made.overall_risk).toMatchObject({
      stop_loss: { type: 'premium_pct', value: 40 },
      target: { type: 'mtm', value_paise: 300000 },
      trailing: { x_paise: 100000, y_paise: 50000 },
      lock_and_trail: { lock_at_paise: 300000, lock_profit_paise: 100000, trail_every_paise: 50000, trail_by_paise: 25000 },
      daily_limits: { max_loss_paise: 800000, max_profit_paise: 900000 },
    })
    expect(made.leg_settings.trail_to_breakeven).toEqual({ mode: 'sl_legs_only' })
    expect(made.overall_reentry).toEqual({ on: 'stop_loss', type: 're_asap', max_count: 1 })
  })
})

describe('the Parameters section', () => {
  it('declares a parameter with its sweep values, and a numeric field set to it writes {"param":…}', async () => {
    await open()
    await userEvent.click(screen.getByRole('button', { name: 'Add a parameter' }))
    const row = within(screen.getByRole('group', { name: 'Parameter 1' }))
    await userEvent.type(row.getByLabelText('Parameter name'), 'sl_pct')
    await userEvent.type(row.getByLabelText('Value'), '25')
    await userEvent.selectOptions(row.getByLabelText('Sweep'), 'range')
    await userEvent.type(row.getByLabelText('From'), '15')
    await userEvent.type(row.getByLabelText('To'), '40')
    await userEvent.type(row.getByLabelText('Step'), '5')
    expect(preview().parameters).toEqual({ sl_pct: { value: 25, sweep: { from: 15, to: 40, step: 5 } } })
    const first = within(screen.getByRole('group', { name: 'Leg 1' }))
    await userEvent.selectOptions(first.getByLabelText('Stop-loss value: set to'), 'sl_pct')
    expect(preview().legs[0].risk.stop_loss).toEqual({ type: 'pct', value: { param: 'sl_pct' } })
    expect(first.getByLabelText('Stop-loss value')).toBeDisabled()
    expect(first.getByLabelText('Stop-loss value')).toHaveValue('sl_pct')
    await userEvent.selectOptions(first.getByLabelText('Stop-loss value: set to'), '')
    expect(first.getByLabelText('Stop-loss value')).toBeEnabled()
    expect(preview().legs[0].risk.stop_loss).toEqual({ type: 'pct', value: null })
  })

  it('offers sweep values as a list, and names two parameters of one name', async () => {
    await open()
    await userEvent.click(screen.getByRole('button', { name: 'Add a parameter' }))
    await userEvent.click(screen.getByRole('button', { name: 'Add a parameter' }))
    const one = within(screen.getByRole('group', { name: 'Parameter 1' }))
    await userEvent.type(one.getByLabelText('Parameter name'), 'x')
    await userEvent.type(one.getByLabelText('Value'), '09:20:00')
    await userEvent.selectOptions(one.getByLabelText('Sweep'), 'values')
    await userEvent.type(one.getByLabelText('Sweep values'), '09:20:00, 09:30:00')
    expect(preview().parameters.x).toEqual({ value: '09:20:00', sweep: { values: ['09:20:00', '09:30:00'] } })
    await userEvent.type(within(screen.getByRole('group', { name: 'Parameter 2' })).getByLabelText('Parameter name'), 'x')
    expect(section('Parameters').getByText('Two parameters are named x: the document keeps only the last.')).toBeInTheDocument()
    await userEvent.click(screen.getByRole('button', { name: 'Remove parameter 2' }))
    expect(screen.queryByRole('group', { name: 'Parameter 2' })).not.toBeInTheDocument()
  })

  it('sets a time field to a parameter too', async () => {
    await open()
    await userEvent.click(screen.getByRole('button', { name: 'Add a parameter' }))
    await userEvent.type(screen.getByLabelText('Parameter name'), 'entry_time')
    await userEvent.selectOptions(section('Timing').getByLabelText('Enters at: set to'), 'entry_time')
    expect(preview().timing.entry).toEqual({ at: { param: 'entry_time' } })
  })
})

describe('validation by path', () => {
  it('marks the field a refused path names, not only its section', async () => {
    await open({
      [`POST ${VALIDATE}`]: json(
        {
          error: {
            code: 'validation_failed',
            message: 'the strategy document is refused',
            details: [{ path: '/legs/1/lots', problem: 'E_TYPE', message: 'lots is a whole number' }],
          },
        },
        400,
      ),
    })
    await userEvent.click(screen.getByRole('button', { name: 'Validate' }))
    await screen.findByRole('alert')
    const second = within(screen.getByRole('group', { name: 'Leg 2' }))
    const first = within(screen.getByRole('group', { name: 'Leg 1' }))
    expect(second.getByLabelText('Lots')).toHaveAttribute('aria-invalid', 'true')
    expect(first.getByLabelText('Lots')).not.toHaveAttribute('aria-invalid')
  })
})
