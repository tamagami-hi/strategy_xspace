import { fireEvent, render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { HelpLine, MoreOptions } from '../../src/builder/Disclosure'
import { json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { CATALOGUE } from './catalogue'
import { begin } from './form'

const VALIDATE = 'POST /api/v1/strategies/validate'
const REFUSED = json(
  {
    error: {
      code: 'validation_failed',
      message: 'the strategy document is refused',
      details: [{ path: '/legs/0/risk/stop_loss', problem: 'E_RANGE', message: 'a stop is above 0' }],
    },
  },
  400,
)

async function open(routes = {}) {
  renderAt('/strategies/new', { 'GET /api/v1/market/underlyings': json(CATALOGUE), ...routes })
  await begin()
  return within(screen.getByRole('navigation', { name: 'Sections' }))
}

function summary() {
  return within(screen.getByRole('complementary', { name: 'Summary' }))
}

afterEach(() => {
  vi.restoreAllMocks()
})

describe('the section index of the builder', () => {
  it("lists the sections in the plan's order with their marks", async () => {
    const index = await open()
    expect(index.getAllByRole('button').map((each) => each.getAttribute('aria-label'))).toEqual([
      'Basics and instrument, done',
      'Timing, done',
      'Entry, done',
      'Legs, done',
      'Exits and risk, done',
      'Filters, done',
      'Parameters, nothing set',
      'Execution, has a warning',
    ])
    await userEvent.type(screen.getByLabelText('Slippage, % of premium'), '0.5')
    expect(index.getByRole('button', { name: 'Execution, done' })).toBeInTheDocument()
  })

  it('warns of the basics until an underlying is chosen and a name given', async () => {
    renderAt('/strategies/new', { 'GET /api/v1/market/underlyings': json(CATALOGUE) })
    expect(await screen.findByRole('button', { name: 'Basics and instrument, has a warning' })).toBeInTheDocument()
    await begin()
    expect(screen.getByRole('button', { name: 'Basics and instrument, done' })).toBeInTheDocument()
  })

  it('jumps to a section and focuses it', async () => {
    const scrolled = vi.fn()
    Element.prototype.scrollIntoView = scrolled
    const index = await open()
    await userEvent.click(index.getByRole('button', { name: 'Legs, done' }))
    expect(scrolled.mock.contexts[0]).toBe(screen.getByRole('group', { name: 'Legs' }))
    expect(screen.getByRole('group', { name: 'Legs' })).toHaveFocus()
    expect(index.getByRole('button', { name: 'Legs, done' })).toHaveAttribute('aria-current', 'location')
  })

  it('marks a section wrong where the server refused a path, and wrong where the form names a problem', async () => {
    const index = await open({ [VALIDATE]: REFUSED })
    await userEvent.click(screen.getByRole('button', { name: 'Validate' }))
    expect(await index.findByRole('button', { name: 'Legs, has a problem' })).toBeInTheDocument()
    await userEvent.click(within(screen.getByRole('group', { name: 'Filters' })).getByRole('button', { name: /^More options/ }))
    await userEvent.type(screen.getByLabelText('Excluded dates'), '2026-02-30')
    expect(index.getByRole('button', { name: 'Filters, has a problem' })).toBeInTheDocument()
  })
})

describe('the sections of the builder', () => {
  it('keeps the less common fields under More options, closed until opened', async () => {
    await open()
    const timing = within(screen.getByRole('group', { name: 'Timing' }))
    const more = timing.getByRole('button', { name: "More options: the session's hours, no re-entry after" })
    expect(more).toHaveAttribute('aria-expanded', 'false')
    expect(timing.getByLabelText('Session starts')).not.toBeVisible()
    expect(timing.getByLabelText('Enters at')).toBeVisible()
    await userEvent.click(more)
    expect(more).toHaveAttribute('aria-expanded', 'true')
    expect(timing.getByLabelText('Session starts')).toBeVisible()
    await userEvent.click(more)
    expect(timing.getByLabelText('Session starts')).not.toBeVisible()
  })

  it('opens More options of its own accord while a value is set there, and closes it when asked', async () => {
    render(
      <MoreOptions holds="a field" isSet>
        <label>
          A field
          <input />
        </label>
      </MoreOptions>,
    )
    expect(screen.getByLabelText('A field')).toBeVisible()
    await userEvent.click(screen.getByRole('button', { name: 'More options: a field' }))
    expect(screen.getByLabelText('A field')).not.toBeVisible()
  })

  it('gives a short line and a ? that opens the rest', async () => {
    render(<HelpLine about="the thing" short="It is short." rest="And here is the rest of it." />)
    expect(screen.getByText('And here is the rest of it.')).not.toBeVisible()
    await userEvent.click(screen.getByRole('button', { name: 'More about the thing' }))
    expect(screen.getByText('And here is the rest of it.')).toBeVisible()
  })

  it('shows a leg on one row, its risk in words, and opens it for stops, targets and re-entry', async () => {
    await open()
    const leg = within(screen.getByRole('group', { name: 'Leg 1' }))
    expect(leg.getByLabelText('Strike')).toBeVisible()
    expect(leg.getByText('a 25% stop')).toBeVisible()
    expect(leg.getByLabelText('Stop-loss')).not.toBeVisible()
    await userEvent.click(leg.getByRole('button', { name: 'Stops, targets and re-entry' }))
    expect(leg.getByLabelText('Stop-loss')).toBeVisible()
    expect(leg.getByLabelText('Re-entry')).toBeVisible()
    expect(leg.getByLabelText('Momentum')).toBeVisible()
  })

  it('says on the closed row what its opened part holds, so a re-entry is never hidden', async () => {
    await open()
    const leg = within(screen.getByRole('group', { name: 'Leg 1' }))
    const opener = leg.getByRole('button', { name: 'Stops, targets and re-entry' })
    await userEvent.click(opener)
    await userEvent.selectOptions(leg.getByLabelText('Re-entry'), 're_cost')
    await userEvent.type(leg.getByLabelText('Re-entries at cost'), '1')
    await userEvent.selectOptions(leg.getByLabelText('Checked on'), 'touch')
    await userEvent.click(opener)
    expect(leg.getByLabelText('Re-entry')).not.toBeVisible()
    expect(leg.getByText('a 25% stop, checks its levels on the touch, re-enters once at cost after its stop')).toBeVisible()
  })

  it('says beside a closed More options what is set inside it, and nothing while it is open or holds nothing', async () => {
    await open()
    const exits = within(screen.getByRole('group', { name: 'Exits and risk' }))
    const more = exits.getByRole('button', { name: /^More options/ })
    expect(exits.queryByText(/^Set here/)).not.toBeInTheDocument()
    await userEvent.click(more)
    await userEvent.selectOptions(exits.getByLabelText('Overall re-entry'), 're_asap')
    await userEvent.type(exits.getByLabelText('Overall re-entries'), '1')
    expect(exits.queryByText(/^Set here/)).not.toBeInTheDocument()
    await userEvent.click(more)
    expect(exits.getByText('Set here: the whole strategy re-enters once straight away after its overall stop.')).toBeVisible()
    const timing = within(screen.getByRole('group', { name: 'Timing' }))
    await userEvent.click(timing.getByRole('button', { name: /^More options/ }))
    fireEvent.change(timing.getByLabelText('No re-entry after'), { target: { value: '14:30:00' } })
    await userEvent.click(timing.getByRole('button', { name: /^More options/ }))
    expect(timing.getByText('Set here: no re-entry after 14:30.')).toBeVisible()
    const execution = within(screen.getByRole('group', { name: 'Execution' }))
    expect(execution.getByText('Set here: strikes are chosen by LTP; a leg that cannot be resolved skips the day.')).toBeVisible()
  })

  it('opens a leg the server refused a stop of, and every leg once the entry waits on momentum', async () => {
    await open({ [VALIDATE]: REFUSED })
    await userEvent.click(screen.getByRole('button', { name: 'Validate' }))
    await screen.findByRole('alert')
    expect(within(screen.getByRole('group', { name: 'Leg 1' })).getByLabelText('Stop-loss')).toBeVisible()
    expect(within(screen.getByRole('group', { name: 'Leg 2' })).getByLabelText('Stop-loss')).not.toBeVisible()
    await userEvent.click(screen.getByRole('radio', { name: 'Simple momentum on a leg' }))
    expect(within(screen.getByRole('group', { name: 'Leg 2' })).getByLabelText('Momentum')).toBeVisible()
  })
})

describe('the summary beside the builder', () => {
  it('says the strategy in plain words as it changes, and that it is not yet checked', async () => {
    await open()
    expect(summary().getByText(/^Sell 1 lot ATM CE and sell 1 lot ATM PE on NIFTY at 09:20\./)).toBeInTheDocument()
    expect(summary().getByText('Not checked since the last change: Validate asks the server.')).toBeInTheDocument()
    const lots = within(screen.getByRole('group', { name: 'Leg 1' })).getByLabelText('Lots')
    await userEvent.clear(lots)
    await userEvent.type(lots, '2')
    expect(summary().getByText(/^Sell 2 lots ATM CE and sell 1 lot ATM PE/)).toBeInTheDocument()
  })

  it('holds the validation result and the Save button', async () => {
    await open({ [VALIDATE]: json({ valid: true, warnings: [] }) })
    await userEvent.click(summary().getByRole('button', { name: 'Validate' }))
    expect(await summary().findByRole('status')).toHaveTextContent('The document is valid.')
    expect(summary().getByRole('button', { name: 'Save as version 1' })).toBeEnabled()
  })
})
