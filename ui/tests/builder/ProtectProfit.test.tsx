import { render, screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useState } from 'react'
import { describe, expect, it } from 'vitest'
import { type LegDraft, straddle, toDocument } from '../../src/builder/draft'
import { readDocument } from '../../src/builder/fromDocument'
import { LegRisk } from '../../src/builder/LegRisk'
import { json } from '../pages/admin/serve'
import { VALIDATE, more, open, openLeg, preview, section, type } from './form'

const MODE = 'Move the stop as the leg profits'
const UNIT = 'Steps measured in'
const A_UNIT = '₹ a unit'
const OF_ENTRY = '% of entry'
const OF_MTM = '₹ of MTM'
const STEP_X = `Each time the premium moves in my favour by ${A_UNIT}`
const STEP_Y = `move the stop closer by ${A_UNIT}`
const LOCK_AT = `Once the premium is in my favour by ${A_UNIT}`
const LOCK_KEEP = 'set the stop to keep'
const LOCK_EVERY = 'then for every further'
const LOCK_MORE = 'keep more'
const AFTER = 'Start only after'
const AFTER_ENTRY = `${AFTER} from entry`
const PER_UNIT = ' (per unit; × lot size × lots for rupees).'
const OVERALL_MODE = 'Move the overall stop as the strategy profits'
const OVERALL_X = `Each time the strategy's MTM rises by ${OF_MTM}`
const OVERALL_Y = `move the overall stop up by ${OF_MTM}`
const OVERALL_AT = `Once the strategy is in profit by ${OF_MTM}`
const BREAKEVEN = "When one leg's stop is hit, move the other legs' stops to entry"

async function protect(name = 'Leg 1') {
  const row = await openLeg(name)
  return within(row.getByRole('group', { name: 'Protect profit' }))
}

function overall() {
  return within(section('Exits and risk').getByRole('group', { name: "Protect the strategy's profit" }))
}

async function lock(group: ReturnType<typeof within>, first: string, [at, keep, every, by]: readonly string[], unit = A_UNIT) {
  await type(group.getByLabelText(first), at)
  await type(group.getByLabelText(`${LOCK_KEEP} ${unit}`), keep)
  await type(group.getByLabelText(`${LOCK_EVERY} ${unit}`), every)
  await type(group.getByLabelText(`${LOCK_MORE} ${unit}`), by)
}

function storedWith(risk: object) {
  const stored = toDocument(straddle())
  return { ...stored, legs: [{ ...stored.legs[0], risk: { ...stored.legs[0].risk, ...risk } }, stored.legs[1]] }
}

function Harness({ start }: { start: LegDraft }) {
  const [draft, setDraft] = useState(start)
  return (
    <>
      <LegRisk draft={draft} change={(patch) => setDraft({ ...draft, ...patch })} path="/legs/0/risk" />
      <output aria-label="Steps written">{JSON.stringify(toDocument({ ...straddle(), legs: [draft] }).legs[0].risk.trailing)}</output>
    </>
  )
}

describe("a leg's Protect profit group, under its stop-loss", () => {
  it('offers one choice, No first, and shows only what the choice needs', async () => {
    await open()
    const group = await protect()
    const mode = group.getByLabelText(MODE)
    expect(within(mode).getAllByRole('option').map((each) => each.textContent)).toEqual(['No', 'In steps', 'Lock a profit', 'Both'])
    expect(mode).toHaveValue('none')
    expect(group.queryByLabelText(STEP_X)).not.toBeInTheDocument()
    expect(group.queryByLabelText(LOCK_AT)).not.toBeInTheDocument()
    expect(group.queryByLabelText(AFTER_ENTRY)).not.toBeInTheDocument()
    const leg = within(screen.getByRole('group', { name: 'Leg 1' }))
    expect(leg.getByLabelText('Stop-loss').compareDocumentPosition(mode) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
  })

  it('moves the stop in steps of one unit, printed after each amount, and says so for a sold leg', async () => {
    await open()
    const group = await protect()
    await userEvent.selectOptions(group.getByLabelText(MODE), 'steps')
    expect(within(group.getByLabelText(UNIT)).getAllByRole('option').map((each) => each.textContent)).toEqual(['₹ a unit', '% of entry'])
    await userEvent.selectOptions(group.getByLabelText(UNIT), 'points')
    await type(group.getByLabelText(STEP_X), '10')
    await type(group.getByLabelText(STEP_Y), '5')
    expect(group.getAllByText('₹ a unit', { selector: 'span' })).toHaveLength(2)
    expect(group.getByText(`Sold: each time the premium falls a further ₹10, the stop moves ₹5 lower${PER_UNIT}`)).toBeInTheDocument()
    expect(preview().legs[0].risk).toMatchObject({
      trailing: { x: { type: 'points', value_paise: 1000 }, y: { type: 'points', value_paise: 500 } },
      lock_and_trail: null,
      timed_trailing: null,
    })
    await type(group.getByLabelText(AFTER_ENTRY), '30m')
    expect(group.getByText('A whole number and s, m or h, such as 90s, 5m or 2h; empty starts at entry.')).toBeInTheDocument()
    expect(preview().legs[0].risk.timed_trailing).toEqual({ start_after: '30m' })
    expect(group.getByText(/^Sold, from 30m after entry: each time/)).toBeInTheDocument()
  })

  it('says the steps of a bought leg in % of entry raise the stop', async () => {
    await open()
    const leg = await openLeg('Leg 1')
    await userEvent.selectOptions(leg.getByLabelText('Action'), 'buy')
    const group = within(leg.getByRole('group', { name: 'Protect profit' }))
    await userEvent.selectOptions(group.getByLabelText(MODE), 'steps')
    await userEvent.selectOptions(group.getByLabelText(UNIT), 'pct')
    await type(group.getByRole('textbox', { name: STEP_X.replace(A_UNIT, OF_ENTRY) }), '10')
    await type(group.getByRole('textbox', { name: STEP_Y.replace(A_UNIT, OF_ENTRY) }), '5')
    expect(group.getAllByText('% of entry', { selector: 'span' })).toHaveLength(2)
    expect(
      group.getByText('Bought: each time the premium rises a further 10% of the entry price, the stop moves 5% of the entry price higher.'),
    ).toBeInTheDocument()
    expect(preview().legs[0].risk.trailing).toEqual({ x: { type: 'pct', value: 10 }, y: { type: 'pct', value: 5 } })
  })

  it('locks a profit in rupees a unit, keeps a start delay, and drops everything hidden on No', async () => {
    await open()
    const group = await protect()
    await userEvent.selectOptions(group.getByLabelText(MODE), 'lock')
    expect(group.queryByLabelText(STEP_X)).not.toBeInTheDocument()
    await lock(group, LOCK_AT, ['20', '5', '10', '5'])
    expect(group.getAllByText('₹ a unit', { selector: 'span' })).toHaveLength(4)
    expect(group.getByRole('textbox', { name: LOCK_AT })).toHaveValue('20')
    expect(group.getByRole('textbox', { name: `${LOCK_MORE} ${A_UNIT}` })).toHaveValue('5')
    await type(group.getByLabelText(AFTER_ENTRY), '5m')
    expect(
      group.getByText(`Sold, from 5m after entry: once the premium is ₹20 below entry, the stop moves to keep ₹5 a unit, then ₹5 more for every further ₹10${PER_UNIT}`),
    ).toBeInTheDocument()
    expect(preview().legs[0].risk).toMatchObject({
      trailing: null,
      timed_trailing: { start_after: '5m' },
      lock_and_trail: { lock_at_paise: 2000, lock_profit_paise: 500, trail_every_paise: 1000, trail_by_paise: 500 },
    })
    await userEvent.selectOptions(group.getByLabelText(MODE), 'both')
    await userEvent.selectOptions(group.getByLabelText(UNIT), 'points')
    await type(group.getByLabelText(STEP_X), '10')
    await type(group.getByLabelText(STEP_Y), '5')
    expect(group.getByText(/; the tighter stop wins \(per unit/)).toBeInTheDocument()
    expect(preview().legs[0].risk.trailing).toEqual({ x: { type: 'points', value_paise: 1000 }, y: { type: 'points', value_paise: 500 } })
    await userEvent.selectOptions(group.getByLabelText(MODE), 'none')
    expect(group.queryByLabelText(AFTER_ENTRY)).not.toBeInTheDocument()
    expect(preview().legs[0].risk).toMatchObject({ trailing: null, lock_and_trail: null, timed_trailing: null })
  })

  it('asks for a stop-loss before steps, marking the choice and the section', async () => {
    await open()
    const leg = await openLeg('Leg 1')
    await userEvent.selectOptions(leg.getByLabelText('Stop-loss'), 'none')
    const group = within(leg.getByRole('group', { name: 'Protect profit' }))
    await userEvent.selectOptions(group.getByLabelText(MODE), 'steps')
    expect(group.getByText('Steps move the stop-loss; set a stop-loss first.')).toBeInTheDocument()
    expect(group.getByLabelText(MODE)).toHaveAttribute('aria-invalid', 'true')
    expect(screen.getByRole('button', { name: 'Legs, has a problem' })).toBeInTheDocument()
    await userEvent.selectOptions(group.getByLabelText(MODE), 'lock')
    expect(group.queryByText('Steps move the stop-loss; set a stop-loss first.')).not.toBeInTheDocument()
  })

  it('checks the lock at its fields before it is saved', async () => {
    await open()
    const group = await protect()
    await userEvent.selectOptions(group.getByLabelText(MODE), 'lock')
    expect(group.getByText('Fill in all four amounts to lock a profit.')).toBeInTheDocument()
    await type(group.getByLabelText(LOCK_AT), '20')
    await type(group.getByLabelText(`${LOCK_KEEP} ${A_UNIT}`), '25')
    expect(group.getByText("The profit kept can't be more than the profit that starts the lock.")).toBeInTheDocument()
    expect(group.getByLabelText(`${LOCK_KEEP} ${A_UNIT}`)).toHaveAttribute('aria-invalid', 'true')
    expect(group.getByLabelText(`${LOCK_EVERY} ${A_UNIT}`)).toHaveAttribute('aria-invalid', 'true')
    expect(group.getByLabelText(LOCK_AT)).not.toHaveAttribute('aria-invalid')
    expect(screen.getByRole('button', { name: 'Legs, has a problem' })).toBeInTheDocument()
    await type(group.getByLabelText(`${LOCK_KEEP} ${A_UNIT}`), '0')
    await type(group.getByLabelText(`${LOCK_EVERY} ${A_UNIT}`), '0')
    await type(group.getByLabelText(`${LOCK_MORE} ${A_UNIT}`), '5')
    expect(group.getByText('The further profit must be above 0.')).toBeInTheDocument()
    expect(group.queryByText(/can't be more than/)).not.toBeInTheDocument()
    await type(group.getByLabelText(`${LOCK_EVERY} ${A_UNIT}`), '10')
    expect(group.queryByText(/must be|Fill in/)).not.toBeInTheDocument()
    expect(screen.getByRole('button', { name: 'Legs, done' })).toBeInTheDocument()
    await type(group.getByLabelText(AFTER_ENTRY), '30 minutes')
    expect(group.getByText('Start only after takes a whole number and s, m or h: 90s, 5m or 2h.')).toBeInTheDocument()
    expect(group.getByLabelText(AFTER_ENTRY)).toHaveAttribute('aria-invalid', 'true')
  })

  it('marks the choice for a refused trailing path, and names the path in words', async () => {
    await open({
      [`POST ${VALIDATE}`]: json(
        {
          error: {
            code: 'validation_failed',
            message: 'the strategy document is refused',
            details: [{ path: '/legs/0/risk/trailing', problem: 'E_TYPE', message: "trailing moves the leg's stop, and the leg has none" }],
          },
        },
        400,
      ),
    })
    await userEvent.click(screen.getByRole('button', { name: 'Validate' }))
    const problems = await screen.findByRole('list', { name: 'Legs: problems' })
    expect(problems).toHaveTextContent("Leg 1, the steps: trailing moves the leg's stop, and the leg has none")
    const group = within(within(screen.getByRole('group', { name: 'Leg 1' })).getByRole('group', { name: 'Protect profit' }))
    expect(group.getByLabelText(MODE)).toHaveAttribute('aria-invalid', 'true')
  })
})

describe('a stored leg whose stop moves, reopened', () => {
  const STEPS = { trailing: { x: { type: 'points', value_paise: 1000 }, y: { type: 'points', value_paise: 500 } }, timed_trailing: { start_after: '30m' } }
  const LOCK = { lock_and_trail: { lock_at_paise: 2000, lock_profit_paise: 0, trail_every_paise: 1000, trail_by_paise: 500 } }
  const MIXED = { trailing: { x: { type: 'pct', value: 10 }, y: { type: 'points', value_paise: 500 } } }

  it.each([
    ['steps', STEPS],
    ['lock', LOCK],
    ['both', { ...STEPS, ...LOCK }],
    ['steps', MIXED],
  ])('opens on %s and saves unchanged', (mode, risk) => {
    const stored = storedWith(risk)
    const { draft, unread } = readDocument(stored)
    expect(unread).toEqual([])
    expect(toDocument(draft)).toEqual(stored)
    render(<LegRisk draft={draft.legs[0]} change={() => undefined} path="/legs/0/risk" />)
    expect(screen.getByLabelText(MODE)).toHaveValue(mode)
  })

  it('opens a start delay bound to a parameter with no problem, and saves it unchanged', () => {
    const stored = storedWith({ ...LOCK, timed_trailing: { start_after: { param: 'delay' } } })
    const { draft, unread } = readDocument(stored)
    expect(unread).toEqual([])
    expect(toDocument(draft)).toEqual(stored)
    render(<LegRisk draft={draft.legs[0]} change={() => undefined} path="/legs/0/risk" />)
    expect(screen.getByLabelText(`${AFTER}: set to`)).toHaveValue('delay')
    expect(screen.getByText(/^Sold, from parameter delay after entry: /)).toBeInTheDocument()
    expect(screen.queryByRole('list', { name: 'Protect profit: problems' })).not.toBeInTheDocument()
  })

  it('prints each step in its own stored unit, and one unit choice sets both once changed', async () => {
    const { draft } = readDocument(storedWith(MIXED))
    render(<Harness start={draft.legs[0]} />)
    expect(screen.getByText('% of entry', { selector: 'span' })).toBeInTheDocument()
    expect(screen.getByText('₹ a unit', { selector: 'span' })).toBeInTheDocument()
    expect(screen.getByText(/the units differ/)).toBeInTheDocument()
    await userEvent.selectOptions(screen.getByLabelText(UNIT), 'points')
    expect(JSON.parse(screen.getByLabelText('Steps written').textContent ?? '')).toEqual({
      x: { type: 'points', value_paise: 1000 },
      y: { type: 'points', value_paise: 500 },
    })
  })
})

describe("the strategy's moved stop, right under the overall stop", () => {
  it('sits after the overall stop and target, outside More options, in rupees of MTM', async () => {
    await open()
    const exits = section('Exits and risk')
    const mode = overall().getByLabelText(OVERALL_MODE)
    expect(mode).toBeVisible()
    expect(within(mode).getAllByRole('option').map((each) => each.textContent)).toEqual(['No', 'In steps', 'Lock a profit', 'Both'])
    expect(exits.getByLabelText('Overall target').compareDocumentPosition(mode) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(mode.compareDocumentPosition(exits.getByRole('button', { name: /^More options/ })) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    await userEvent.selectOptions(mode, 'lock')
    expect(overall().getByText('In ₹ of MTM (the whole strategy), not per unit.')).toBeInTheDocument()
    await lock(overall(), OVERALL_AT, ['2000', '500', '500', '250'], OF_MTM)
    expect(overall().getAllByText('₹ of MTM', { selector: 'span' })).toHaveLength(4)
    expect(overall().getByRole('textbox', { name: `${LOCK_EVERY} ${OF_MTM}` })).toHaveValue('500')
    expect(overall().getByLabelText(OVERALL_AT)).toHaveValue('2000')
    expect(overall().getByText('When the strategy is ₹2,000 in profit, the stop moves to keep ₹500, then ₹250 more for every further ₹500.')).toBeInTheDocument()
    expect(preview().overall_risk.lock_and_trail).toEqual({
      lock_at_paise: 200000,
      lock_profit_paise: 50000,
      trail_every_paise: 50000,
      trail_by_paise: 25000,
    })
    await userEvent.selectOptions(mode, 'both')
    await type(overall().getByLabelText(OVERALL_X), '1000')
    await type(overall().getByLabelText(OVERALL_Y), '500')
    expect(overall().getByText(/^For every ₹1,000 of profit the strategy reaches, the overall stop moves ₹500 up; when the strategy/)).toBeInTheDocument()
    expect(preview().overall_risk.trailing).toEqual({ x_paise: 100000, y_paise: 50000 })
    await userEvent.selectOptions(mode, 'steps')
    expect(preview().overall_risk).toMatchObject({ trailing: { x_paise: 100000, y_paise: 50000 }, lock_and_trail: null })
    expect(exits.getByRole('button', { name: /^More options/ })).toHaveAttribute('aria-expanded', 'false')
  })

  it('asks for an overall stop-loss before steps', async () => {
    await open()
    await userEvent.selectOptions(section('Exits and risk').getByLabelText('Overall stop-loss in'), 'none')
    await userEvent.selectOptions(overall().getByLabelText(OVERALL_MODE), 'steps')
    expect(overall().getByText('Steps move the overall stop-loss; set an overall stop-loss first.')).toBeInTheDocument()
    expect(overall().getByLabelText(OVERALL_MODE)).toHaveAttribute('aria-invalid', 'true')
  })

  it("names what moving the other legs' stops to entry does, keeping its values", async () => {
    await open()
    await more('Exits and risk')
    const choice = section('Exits and risk').getByLabelText(BREAKEVEN)
    expect(within(choice).getAllByRole('option').map((each) => [(each as HTMLOptionElement).value, each.textContent])).toEqual([
      ['none', 'no'],
      ['all_legs', 'every other leg'],
      ['sl_legs_only', 'only legs with a stop'],
    ])
    await userEvent.selectOptions(choice, 'sl_legs_only')
    expect(preview().leg_settings.trail_to_breakeven).toEqual({ mode: 'sl_legs_only' })
  })
})
