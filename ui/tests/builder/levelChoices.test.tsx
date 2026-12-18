import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useState } from 'react'
import { describe, expect, it } from 'vitest'
import { type LegDraft, leg, straddle, toDocument } from '../../src/builder/draft'
import { LegRisk } from '../../src/builder/LegRisk'

const MODE = 'Move the stop as the leg profits'
const UNIT = 'Steps measured in'
const UNDERLYING_POINTS = 'underlying points'
const NO_TRAIL = 'A stop on delta does not trail or lock a profit.'

function Harness({ start }: { start: LegDraft }) {
  const [draft, setDraft] = useState(start)
  return (
    <>
      <LegRisk draft={draft} change={(patch) => setDraft({ ...draft, ...patch })} path="/legs/0/risk" />
      <output aria-label="Risk written">{JSON.stringify(toDocument({ ...straddle(), legs: [draft] }).legs[0].risk)}</output>
    </>
  )
}

function written() {
  return JSON.parse(screen.getByLabelText('Risk written').textContent ?? '{}')
}

function options(label: string) {
  return within(screen.getByLabelText(label)).getAllByRole('option').map((each) => each.getAttribute('value'))
}

function protect() {
  return screen.queryByRole('group', { name: 'Protect profit' })
}

describe("a leg's stop and target on delta or the underlying, in the form", () => {
  it('offers underlying points and delta beside every earlier level, None first', () => {
    render(<Harness start={leg('a', 'CE')} />)
    expect(options('Stop-loss')).toEqual(['none', 'pct', 'points', 'premium', 'expr', 'underlying', 'delta'])
    expect(options('Target')).toEqual(['none', 'pct', 'points', 'premium', 'expr', 'underlying', 'delta'])
  })

  it('offers delta only on an option leg, keeping one a stored document already holds', () => {
    render(<Harness start={{ ...leg('a', 'CE'), instrument: 'future', targetKind: 'delta', targetValue: '0.1' }} />)
    expect(options('Stop-loss')).not.toContain('delta')
    expect(options('Target')).toContain('delta')
  })

  it('writes a delta stop and target the user types', async () => {
    render(<Harness start={leg('a', 'CE')} />)
    await userEvent.selectOptions(screen.getByLabelText('Stop-loss'), 'delta')
    await userEvent.clear(screen.getByLabelText('Stop-loss value'))
    await userEvent.type(screen.getByLabelText('Stop-loss value'), '0.5')
    await userEvent.selectOptions(screen.getByLabelText('Target'), 'delta')
    await userEvent.type(screen.getByLabelText('Target value'), '0.05')
    expect(written()).toMatchObject({ stop_loss: { type: 'delta', value: 0.5 }, target: { type: 'delta', value: 0.05 } })
  })

  it('offers no trailing and no lock beside a delta stop, and clears what it held', async () => {
    const trailed = {
      ...leg('a', 'CE'),
      trailXKind: 'pct' as const,
      trailX: '10',
      trailY: '5',
      timedAfter: '5m',
      lockAt: '20',
      lockProfit: '5',
      trailEvery: '10',
      trailBy: '5',
    }
    render(<Harness start={trailed} />)
    expect(protect()).toBeInTheDocument()
    await userEvent.selectOptions(screen.getByLabelText('Stop-loss'), 'delta')
    expect(protect()).not.toBeInTheDocument()
    expect(screen.queryByLabelText(MODE)).not.toBeInTheDocument()
    expect(screen.getByText(NO_TRAIL)).toBeInTheDocument()
    expect(written()).toMatchObject({ trailing: null, timed_trailing: null, lock_and_trail: null })
  })

  it('keeps trailing and the lock beside a delta target on a premium stop', async () => {
    render(<Harness start={leg('a', 'CE')} />)
    await userEvent.selectOptions(screen.getByLabelText('Target'), 'delta')
    expect(protect()).toBeInTheDocument()
    expect(screen.queryByText(NO_TRAIL)).not.toBeInTheDocument()
  })

  it('trails an underlying stop in underlying points only, and keeps the lock on the premium', async () => {
    render(<Harness start={{ ...leg('a', 'CE'), stopKind: 'underlying', stopValue: '50' }} />)
    const group = within(protect() as HTMLElement)
    expect(within(group.getByLabelText(MODE)).getAllByRole('option').map((each) => each.textContent)).toEqual(['No', 'In steps', 'Lock a profit', 'Both'])
    await userEvent.selectOptions(group.getByLabelText(MODE), 'both')
    expect(within(group.getByLabelText(UNIT)).getAllByRole('option').map((each) => each.textContent)).toEqual([UNDERLYING_POINTS])
    await userEvent.type(group.getByLabelText(`Each time the underlying moves in my favour by ${UNDERLYING_POINTS}`), '20')
    await userEvent.type(group.getByLabelText(`move the stop closer by ${UNDERLYING_POINTS}`), '10')
    expect(group.getByLabelText('Once the premium is in my favour by ₹ a unit')).toBeInTheDocument()
    expect(written().trailing).toEqual({ x: { type: 'underlying', value_paise: 2000 }, y: { type: 'underlying', value_paise: 1000 } })
  })

  it('moves steps to the unit of the stop chosen, and back to the premium for a premium stop', async () => {
    render(<Harness start={{ ...leg('a', 'CE'), trailXKind: 'pct', trailX: '10', trailYKind: 'pct', trailY: '5' }} />)
    await userEvent.selectOptions(screen.getByLabelText('Stop-loss'), 'underlying')
    expect(written().trailing).toEqual({ x: { type: 'underlying', value_paise: 1000 }, y: { type: 'underlying', value_paise: 500 } })
    await userEvent.selectOptions(screen.getByLabelText('Stop-loss'), 'points')
    expect(written().trailing).toEqual({ x: { type: 'pct', value: 10 }, y: { type: 'pct', value: 5 } })
  })

  it('keeps the steps of a premium stop as they were when the stop moves between premium levels', async () => {
    render(<Harness start={{ ...leg('a', 'CE'), trailXKind: 'points', trailX: '10', trailYKind: 'pct', trailY: '5' }} />)
    await userEvent.selectOptions(screen.getByLabelText('Stop-loss'), 'premium')
    expect(written().trailing).toEqual({ x: { type: 'points', value_paise: 1000 }, y: { type: 'pct', value: 5 } })
  })
})
