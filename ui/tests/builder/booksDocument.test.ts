import { describe, expect, it } from 'vitest'
import { type Draft, straddle, toDocument } from '../../src/builder/draft'
import { fromDocument, readDocument } from '../../src/builder/fromDocument'
import { inPlainWords } from '../../src/builder/plainWords'
import { CALL_ENTRY, LADDER, NO_BOOKS, PER_SIDE_BARE, PUT_ENTRY, SPIKE_PAIR } from './spikePair'

function entryOf(document: unknown) {
  return (document as { entry: { sides: object[] } & object }).entry
}

describe('books under a condition entry with sides, read and written', () => {
  it('reads and writes the spike put and its call, each side its own book, unchanged', () => {
    const { draft, unread } = readDocument(SPIKE_PAIR)
    expect(unread).toEqual([])
    expect(draft.books).toBe('per_side')
    expect(draft.sides.map(({ maxEntries, exits }) => ({ maxEntries, exits }))).toEqual([
      { maxEntries: '1', exits: [{ expr: LADDER, exit: 'all' }] },
      { maxEntries: '1', exits: [] },
    ])
    expect(toDocument(draft)).toEqual(SPIKE_PAIR)
    expect(Object.keys(entryOf(toDocument(draft)).sides[1])).toEqual(['expr', 'open', 'max_entries'])
  })

  it('keeps each side its own book with no field of a side its own', () => {
    const { draft, unread } = readDocument(PER_SIDE_BARE)
    expect(unread).toEqual([])
    const written = toDocument(draft)
    expect(written).toEqual(PER_SIDE_BARE)
    expect(entryOf(written).sides.map(Object.keys)).toEqual([
      ['expr', 'open'],
      ['expr', 'open'],
    ])
  })

  it('saves a document without books without it', () => {
    const { draft, unread } = readDocument(NO_BOOKS)
    expect(unread).toEqual([])
    expect(draft.books).toBe('shared')
    const written = toDocument(draft)
    expect(written).toEqual(NO_BOOKS)
    expect(Object.keys(entryOf(written))).toEqual(['type', 'max_entries', 'sides'])
    expect(JSON.stringify(written)).not.toContain('books')
  })

  it('reads a book named shared as the default it is', () => {
    const named = { ...NO_BOOKS, entry: { ...NO_BOOKS.entry, books: 'shared' } }
    expect(readDocument(named).unread).toEqual([])
    expect(fromDocument(named).books).toBe('shared')
  })

  it('writes no field of a side under one shared book, and keeps them for a switch back', () => {
    const pair = fromDocument(SPIKE_PAIR)
    const shared: Draft = { ...pair, books: 'shared' }
    expect(toDocument(shared)).toEqual(NO_BOOKS)
    expect(entryOf(toDocument(shared)).sides.map(Object.keys)).toEqual([
      ['expr', 'open'],
      ['expr', 'open'],
    ])
    expect(toDocument({ ...shared, books: 'per_side' })).toEqual(SPIKE_PAIR)
  })

  it('names the fields of a side that a shared book cannot hold, never dropping them silently', () => {
    const { books, ...entry } = SPIKE_PAIR.entry
    expect(books).toBe('per_side')
    expect(readDocument({ ...SPIKE_PAIR, entry }).unread).toEqual([
      '/entry/sides/0/max_entries',
      '/entry/sides/0/exit_conditions',
      '/entry/sides/1/max_entries',
    ])
  })

  it("reads back a side's cap set by a parameter", () => {
    const capped = { ...SPIKE_PAIR, entry: { ...SPIKE_PAIR.entry, sides: [{ ...SPIKE_PAIR.entry.sides[0], max_entries: { param: 'puts' } }] } }
    const { draft, unread } = readDocument(capped)
    expect(unread).toEqual([])
    expect(draft.sides[0].maxEntries).toBe('=puts')
    expect(toDocument(draft)).toEqual(capped)
  })
})

describe('books in plain words', () => {
  it("says each side's book, cap and exits for the spike put and its call", () => {
    const words = inPlainWords(fromDocument(SPIKE_PAIR))
    expect(words[0]).toBe(
      'Sell 1 lot ATM PE, buy 1 lot OTM 4 PE, sell 1 lot ATM CE and buy 1 lot OTM 4 CE on NIFTY between 09:20 and 15:00, ' +
        `opening pe_short and pe_hedge when ${PUT_ENTRY} turns true, or ce_short and ce_hedge when ${CALL_ENTRY} turns true, at most 2 times a day.`,
    )
    expect(words.slice(1, 4)).toEqual([
      'Each side keeps its own book: at its entry the overall stop, target, trail and lock start afresh, and an overall stop or target ends only that book.',
      `Side 1 enters at most once a day and closes its legs when ${LADDER} holds.`,
      'Side 2 enters at most once a day.',
    ])
  })

  it('says a side with no cap or exit of its own, and two exits of one side', () => {
    const pair = fromDocument(SPIKE_PAIR)
    const [put, call] = pair.sides
    const draft: Draft = {
      ...pair,
      sides: [
        { ...put, maxEntries: '3', exits: [{ expr: 'mtm < -500', exit: 'all' }, { expr: 'spot < 25000', exit: 'all' }] },
        { ...call, maxEntries: ' ', exits: [] },
      ],
    }
    expect(inPlainWords(draft).slice(2, 4)).toEqual([
      'Side 1 enters at most 3 times a day and closes its legs when mtm < -500 or spot < 25000 holds.',
      'Side 2 has no cap or exit condition of its own.',
    ])
  })

  it('says nothing of books under one shared book', () => {
    const words = inPlainWords({ ...fromDocument(SPIKE_PAIR), books: 'shared' }).join(' ')
    expect(words).not.toMatch(/book|Side 1/)
  })

  it('says one entry a day as once', () => {
    const draft: Draft = { ...straddle(), entry: 'between', entryKind: 'condition', expr: 'spot > 25000', maxEntries: '1' }
    expect(inPlainWords(draft)[0]).toContain('when spot > 25000 turns true, at most once a day.')
  })
})
