import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { json } from '../pages/admin/serve'
import { VALIDATE, more, open, openLeg, preview, section, type } from './form'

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
    const first = await openLeg('Leg 1')
    await userEvent.selectOptions(first.getByLabelText('Move the stop as the leg profits'), 'both')
    await userEvent.selectOptions(first.getByLabelText('Steps measured in'), 'points')
    await type(first.getByLabelText('Each time the premium moves in my favour by ₹ a unit'), '10')
    await type(first.getByLabelText('move the stop closer by ₹ a unit'), '5')
    await type(first.getByLabelText('Start only after from entry'), '30m')
    await type(first.getByLabelText('Once the premium is in my favour by ₹ a unit'), '20')
    await type(first.getByLabelText('set the stop to keep ₹ a unit'), '5')
    await type(first.getByLabelText('then for every further ₹ a unit'), '10')
    await type(first.getByLabelText('keep more ₹ a unit'), '5')
    await userEvent.selectOptions(first.getByLabelText('Re-entry'), 're_momentum')
    await userEvent.selectOptions(first.getByLabelText('Re-enters after'), 'both')
    await type(first.getByLabelText('Re-entries on momentum'), '2')
    const leg = preview().legs[0]
    expect(leg.risk.trailing).toEqual({ x: { type: 'points', value_paise: 1000 }, y: { type: 'points', value_paise: 500 } })
    expect(leg.risk.timed_trailing).toEqual({ start_after: '30m' })
    expect(leg.risk.lock_and_trail).toEqual({ lock_at_paise: 2000, lock_profit_paise: 500, trail_every_paise: 1000, trail_by_paise: 500 })
    expect(leg.reentry).toEqual({ on: 'both', type: 're_momentum', max_count: 2 })
  })

  it('re-enters only once a kind is chosen, its count blank until typed, for a leg that starts there, is added or is lazy', async () => {
    await open()
    await userEvent.click(screen.getByRole('button', { name: 'Add a leg' }))
    await userEvent.click(screen.getByRole('button', { name: 'Add a lazy leg' }))
    for (const name of ['Leg 1', 'Leg 3', 'Lazy leg 1']) {
      const row = await openLeg(name)
      const kinds = within(row.getByLabelText('Re-entry')).getAllByRole('option').map((each) => each.textContent)
      expect(kinds[0]).toBe('none')
      expect(row.getByLabelText('Re-entry')).toHaveValue('none')
      expect(row.queryByLabelText('Re-enters after')).not.toBeInTheDocument()
      expect(row.queryByLabelText(/^Re-entries/)).not.toBeInTheDocument()
    }
    expect(preview().legs.map((each: { reentry: unknown }) => each.reentry)).toEqual([null, null, null])
    expect(preview().lazy_legs[0].reentry).toBeNull()
    const first = within(screen.getByRole('group', { name: 'Leg 1' }))
    await userEvent.selectOptions(first.getByLabelText('Re-entry'), 're_cost')
    expect(first.getByLabelText('Re-enters after')).toHaveValue('stop_loss')
    expect(first.getByLabelText('Re-entries at cost')).toHaveValue('')
    await type(first.getByLabelText('Re-entries at cost'), '1')
    expect(preview().legs[0].reentry).toEqual({ on: 'stop_loss', type: 're_cost', max_count: 1 })
    await userEvent.selectOptions(first.getByLabelText('Re-entry'), 'none')
    expect(preview().legs[0].reentry).toBeNull()
  })

  it('adds a lazy leg, links it, and a removed lazy leg takes its links with it', async () => {
    await open()
    await userEvent.click(screen.getByRole('button', { name: 'Add a lazy leg' }))
    expect(preview().lazy_legs.map((each: { id: string }) => each.id)).toEqual(['lazy_3'])
    const first = await openLeg('Leg 1')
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

describe('the Exits and risk section', () => {
  it('writes the stop and target in the units chosen, trailing, lock-and-trail and the daily limits', async () => {
    await open()
    await more('Exits and risk')
    const overall = section('Exits and risk')
    await userEvent.selectOptions(overall.getByLabelText('Overall stop-loss in'), 'premium_pct')
    await type(overall.getByLabelText('Overall stop-loss, % of combined premium'), '40')
    await userEvent.selectOptions(overall.getByLabelText('Overall target'), 'mtm')
    await type(overall.getByLabelText('Overall target, ₹ of MTM profit'), '3000')
    await userEvent.selectOptions(overall.getByLabelText('Move the overall stop as the strategy profits'), 'both')
    await type(overall.getByLabelText("Each time the strategy's MTM rises by ₹ of MTM"), '1000')
    await type(overall.getByLabelText('move the overall stop up by ₹ of MTM'), '500')
    await type(overall.getByLabelText('Once the strategy is in profit by ₹ of MTM'), '3000')
    await type(overall.getByLabelText('set the stop to keep ₹ of MTM'), '1000')
    await type(overall.getByLabelText('then for every further ₹ of MTM'), '500')
    await type(overall.getByLabelText('keep more ₹ of MTM'), '250')
    await type(overall.getByLabelText('Daily max loss, ₹'), '8000')
    await type(overall.getByLabelText('Daily max profit, ₹'), '9000')
    await userEvent.selectOptions(overall.getByLabelText("When one leg's stop is hit, move the other legs' stops to entry"), 'sl_legs_only')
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

describe('the overall stop-loss', () => {
  it('can be none: the first choice, which hides its value and writes null, and the summary says nothing of it', async () => {
    await open()
    const overall = section('Exits and risk')
    const kind = overall.getByLabelText('Overall stop-loss in')
    expect(within(kind).getAllByRole('option').map((each) => each.textContent)).toEqual(['none', '₹ of MTM', '% of combined premium'])
    expect(kind).toHaveValue('mtm')
    expect(preview().overall_risk.stop_loss).toEqual({ type: 'mtm', value_paise: -600000 })
    await userEvent.selectOptions(kind, 'none')
    expect(overall.queryByLabelText(/^Overall stop-loss,/)).not.toBeInTheDocument()
    expect(preview().overall_risk.stop_loss).toBeNull()
    expect(screen.getByRole('complementary', { name: 'Summary' })).not.toHaveTextContent(/overall/)
    await userEvent.selectOptions(kind, 'mtm')
    expect(overall.getByLabelText('Overall stop-loss, ₹ of MTM loss')).toHaveValue('6000')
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
