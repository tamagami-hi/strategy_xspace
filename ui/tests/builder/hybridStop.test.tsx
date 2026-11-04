import { fireEvent, screen, waitFor } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { type Draft, straddle, toDocument } from '../../src/builder/draft'
import { fromDocument, readDocument } from '../../src/builder/fromDocument'
import { json } from '../pages/admin/serve'
import { renderAt } from '../support/routed'
import { CATALOGUE } from './catalogue'

const HYBRID_LABEL = 'Hybrid stop'
const ACTIVATION = 'Activation, % of combined premium'
const BASE = 'Base stop, ₹ of combined premium'
const HARD = 'Hard stop, ₹ of combined premium'
const SCALING = 'Scaling, ₹ of premium per point of rise'
const TRAIL = 'Trail the premium'
const DISTANCE = 'Trail distance, ₹ above the premium'

function hybrid(patch: Partial<Draft>) {
  return toDocument({ ...straddle(), ...patch }).overall_risk.hybrid_stop_loss
}

const FILLED: Partial<Draft> = { hybridActivation: '30', hybridBase: '150', hybridHard: '102.50' }

describe('the hybrid stop in the document (SPEC-7)', () => {
  it('writes nothing until a mode is chosen', () => {
    expect(hybrid({})).toBeNull()
  })

  it('writes protect_profit with only what that mode needs', () => {
    expect(hybrid({ ...FILLED, hybridMode: 'protect_profit' })).toEqual({
      mode: 'protect_profit',
      activation_decay_percent: 30,
      base_sl: 15000,
      hard_sl: 10250,
      trail_down_with_profit: false,
    })
  })

  it('writes cut_loss with its scaling factor in paise', () => {
    expect(hybrid({ ...FILLED, hybridMode: 'cut_loss', hybridScaling: '100' })).toEqual({
      mode: 'cut_loss',
      activation_decay_percent: 30,
      base_sl: 15000,
      hard_sl: 10250,
      scaling_factor: 10000,
      trail_down_with_profit: false,
    })
  })

  it('adds the trail distance only while trailing is on', () => {
    const on = { ...FILLED, hybridMode: 'protect_profit', hybridTrail: true, hybridTrailDistance: '25' } as const
    expect(hybrid(on)).toMatchObject({ trail_down_with_profit: true, trail_distance_paise: 2500 })
    expect(hybrid({ ...on, hybridTrail: false })).not.toHaveProperty('trail_distance_paise')
  })

  it('drops the scaling factor on going back to a mode that has none', () => {
    expect(hybrid({ ...FILLED, hybridMode: 'protect_profit', hybridScaling: '100' })).not.toHaveProperty('scaling_factor')
  })

  it('invents no value: what a mode needs and is left blank goes to the server as blank', () => {
    expect(hybrid({ hybridMode: 'cut_loss' })).toEqual({
      mode: 'cut_loss',
      activation_decay_percent: null,
      base_sl: null,
      hard_sl: null,
      scaling_factor: null,
      trail_down_with_profit: false,
    })
  })

  it.each<[string, Partial<Draft>]>([
    ['protect_profit', { ...FILLED, hybridMode: 'protect_profit' }],
    ['cut_loss', { ...FILLED, hybridMode: 'cut_loss', hybridScaling: '100' }],
    ['trailing', { ...FILLED, hybridMode: 'cut_loss', hybridScaling: '100', hybridTrail: true, hybridTrailDistance: '25' }],
  ])('reads %s back whole', (_, patch) => {
    const written = toDocument({ ...straddle(), ...patch })
    expect(toDocument(fromDocument(written))).toEqual(written)
    expect(readDocument(written).unread).toEqual([])
  })
})

describe('the hybrid stop on the builder', () => {
  const open = async () => {
    renderAt('/strategies/new', { 'GET /api/v1/market/underlyings': json(CATALOGUE) })
    return screen.findByLabelText(HYBRID_LABEL)
  }
  const choose = async (mode: string) => userEvent.selectOptions(await open(), mode)
  const preview = () => JSON.parse(screen.getByLabelText('The document as JSON').textContent ?? '{}')

  it('shows only the choice until a mode is chosen', async () => {
    await open()
    for (const label of [ACTIVATION, BASE, HARD, SCALING, DISTANCE]) {
      expect(screen.queryByLabelText(label)).not.toBeInTheDocument()
    }
    expect(screen.queryByLabelText(TRAIL)).not.toBeInTheDocument()
  })

  it('shows protect profit its own settings, all of them empty', async () => {
    await choose('protect_profit')
    for (const label of [ACTIVATION, BASE, HARD]) {
      expect(screen.getByLabelText(label)).toHaveValue('')
    }
    expect(screen.queryByLabelText(SCALING)).not.toBeInTheDocument()
    expect(screen.getByLabelText(TRAIL)).not.toBeChecked()
    expect(screen.queryByLabelText(DISTANCE)).not.toBeInTheDocument()
    expect(screen.getByText(/Holds the base stop until the combined premium has fallen/)).toBeInTheDocument()
  })

  it('shows cut loss its scaling factor, empty', async () => {
    await choose('cut_loss')
    expect(screen.getByLabelText(SCALING)).toHaveValue('')
    expect(screen.getByText(/The hard stop holds from the start/)).toBeInTheDocument()
  })

  it('asks for the distance only once trailing is on, in either mode', async () => {
    await choose('cut_loss')
    await userEvent.click(screen.getByLabelText(TRAIL))
    expect(screen.getByLabelText(DISTANCE)).toHaveValue('')
    await userEvent.click(screen.getByLabelText(TRAIL))
    expect(screen.queryByLabelText(DISTANCE)).not.toBeInTheDocument()
  })

  it('writes what is typed into the document', async () => {
    await choose('cut_loss')
    fireEvent.change(screen.getByLabelText(ACTIVATION), { target: { value: '30' } })
    fireEvent.change(screen.getByLabelText(SCALING), { target: { value: '100' } })
    await waitFor(() =>
      expect(preview().overall_risk.hybrid_stop_loss).toMatchObject({
        mode: 'cut_loss',
        activation_decay_percent: 30,
        scaling_factor: 10000,
      }),
    )
  })
})
