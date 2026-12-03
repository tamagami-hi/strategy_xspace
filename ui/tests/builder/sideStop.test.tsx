import { screen, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { describe, expect, it } from 'vitest'
import { toDocument } from '../../src/builder/draft'
import { fromDocument, readDocument } from '../../src/builder/fromDocument'
import { inPlainWords } from '../../src/builder/plainWords'
import { open, preview, section, type } from './form'
import { SPIKE_PAIR } from './spikePair'

const [PUT, CALL] = SPIKE_PAIR.entry.sides

function withStops(put: object | null, call: object | null) {
  const own = (side: object, stop: object | null) => (stop === null ? side : { ...side, stop_loss: stop })
  return { ...SPIKE_PAIR, entry: { ...SPIKE_PAIR.entry, sides: [own(PUT, put), own(CALL, call)] } }
}

const PUT_HALF = { type: 'premium_pct', value: 50 }
const CALL_THREE_QUARTERS = { type: 'premium_pct', value: 75 }
const STOPS_APART = withStops(PUT_HALF, CALL_THREE_QUARTERS)

function side(number: number) {
  return within(screen.getByRole('group', { name: `Side ${number}` }))
}

async function sidesEachItsOwn() {
  await userEvent.click(screen.getByRole('radio', { name: 'Sides, each its own expression' }))
  await userEvent.click(section('Entry').getByRole('radio', { name: 'Each side its own book' }))
}

describe("a side's own stop, read and written", () => {
  it('reads and writes the put at 50% and the call at 75% of their own premium unchanged', () => {
    const { draft, unread } = readDocument(STOPS_APART)
    expect(unread).toEqual([])
    expect(draft.sides.map(({ stopKind, stop }) => ({ stopKind, stop }))).toEqual([
      { stopKind: 'premium_pct', stop: '50' },
      { stopKind: 'premium_pct', stop: '75' },
    ])
    expect(toDocument(draft)).toEqual(STOPS_APART)
  })

  it('reads and writes a side stop in rupees of MTM loss and one set by a parameter', () => {
    const stops = withStops({ type: 'mtm', value_paise: -90_000 }, { type: 'premium_pct', value: { param: 'call_stop' } })
    const { draft, unread } = readDocument(stops)
    expect(unread).toEqual([])
    expect(draft.sides.map(({ stopKind, stop }) => [stopKind, stop])).toEqual([
      ['mtm', '900'],
      ['premium_pct', '=call_stop'],
    ])
    expect(toDocument(draft)).toEqual(stops)
  })

  it('keeps a side without a stop of its own on the overall stop, writing no stop_loss', () => {
    const { draft, unread } = readDocument(withStops(null, CALL_THREE_QUARTERS))
    expect(unread).toEqual([])
    expect(draft.sides[0]).toMatchObject({ stopKind: 'none', stop: '' })
    const written = toDocument(draft) as unknown as typeof STOPS_APART
    expect(Object.keys(written.entry.sides[0])).toEqual(['expr', 'open', 'max_entries', 'exit_conditions'])
    expect(toDocument(fromDocument(SPIKE_PAIR))).toEqual(SPIKE_PAIR)
  })

  it("names a side's stop under one shared book as unread, and never writes it there", () => {
    const { books, ...entry } = STOPS_APART.entry
    expect(books).toBe('per_side')
    const shared = { ...STOPS_APART, entry }
    expect(readDocument(shared).unread).toEqual(expect.arrayContaining(['/entry/sides/0/stop_loss', '/entry/sides/1/stop_loss']))
    expect(JSON.stringify(toDocument(fromDocument(shared)))).not.toContain('"stop_loss":{"type":"premium_pct","value":75}')
  })

  it("says each side's own stop in plain words", () => {
    const words = inPlainWords(fromDocument(STOPS_APART))
    expect(words.slice(2, 4)).toEqual([
      expect.stringMatching(/^Side 1 enters at most once a day, closes its legs when .+ holds and stops at 50% of its own combined premium\.$/),
      'Side 2 enters at most once a day and stops at 75% of its own combined premium.',
    ])
  })
})

describe("a side's own stop in the builder", () => {
  it('shows only with each side its own book, writes the chosen stop and keeps it through one shared book', async () => {
    await open()
    await userEvent.click(screen.getByRole('radio', { name: 'Sides, each its own expression' }))
    expect(side(2).queryByLabelText('Side 2 stop-loss in')).not.toBeInTheDocument()
    await userEvent.click(section('Entry').getByRole('radio', { name: 'Each side its own book' }))
    expect(side(2).getByLabelText('Side 2 stop-loss in')).toHaveValue('none')
    await userEvent.selectOptions(side(2).getByLabelText('Side 2 stop-loss in'), 'premium_pct')
    await type(side(2).getByLabelText('Side 2 stop-loss, % of its own combined premium'), '75')
    expect(preview().entry.sides[1].stop_loss).toEqual(CALL_THREE_QUARTERS)
    expect(preview().entry.sides[0]).not.toHaveProperty('stop_loss')
    await userEvent.click(section('Entry').getByRole('radio', { name: 'One shared book' }))
    expect(preview().entry.sides[1]).not.toHaveProperty('stop_loss')
    expect(side(2).queryByLabelText('Side 2 stop-loss in')).not.toBeInTheDocument()
    await userEvent.click(section('Entry').getByRole('radio', { name: 'Each side its own book' }))
    expect(preview().entry.sides[1].stop_loss).toEqual(CALL_THREE_QUARTERS)
  })

  it("writes a side's stop in rupees as an MTM loss, and none when set back to the overall stop", async () => {
    await open()
    await sidesEachItsOwn()
    await userEvent.selectOptions(side(1).getByLabelText('Side 1 stop-loss in'), 'mtm')
    await type(side(1).getByLabelText('Side 1 stop-loss, ₹ of its own MTM loss'), '900')
    expect(preview().entry.sides[0].stop_loss).toEqual({ type: 'mtm', value_paise: -90_000 })
    await userEvent.selectOptions(side(1).getByLabelText('Side 1 stop-loss in'), 'none')
    expect(preview().entry.sides[0]).not.toHaveProperty('stop_loss')
  })

  it('names under one shared book a side that keeps only a stop, never dropping it silently', async () => {
    await open()
    await sidesEachItsOwn()
    await userEvent.selectOptions(side(2).getByLabelText('Side 2 stop-loss in'), 'premium_pct')
    await type(side(2).getByLabelText('Side 2 stop-loss, % of its own combined premium'), '75')
    await userEvent.click(section('Entry').getByRole('radio', { name: 'One shared book' }))
    expect(section('Entry').getByText('Side 2 keeps a cap, a stop or exit conditions here that one shared book does not save.')).toBeInTheDocument()
  })
})
