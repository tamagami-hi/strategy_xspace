import { describe, expect, it } from 'vitest'
import { bytesText, countText, daysText, enforcedText, storeText } from '../../../src/pages/admin/format'

const STORE = { configured: true, budget_gib: 800, used_bytes: 1024 ** 3, stored_days: 1, days: [] }

describe('bytesText', () => {
  it('says whole bytes below a KiB and is exact at each power of 1024', () => {
    expect(bytesText(0)).toBe('0 B')
    expect(bytesText(1023)).toBe('1023 B')
    expect(bytesText(1024)).toBe('1.00 KiB')
    expect(bytesText(1024 ** 2)).toBe('1.00 MiB')
    expect(bytesText(1024 ** 3)).toBe('1.00 GiB')
    expect(bytesText(1024 ** 4)).toBe('1.00 TiB')
  })

  it('stays in TiB above it', () => {
    expect(bytesText(2048 * 1024 ** 4)).toBe('2048.00 TiB')
  })
})

describe('counts', () => {
  it('groups digits the Indian way and says one day as one', () => {
    expect(countText(123456)).toBe('1,23,456')
    expect(daysText(1)).toBe('1 day')
    expect(daysText(1200)).toBe('1,200 days')
  })
})

describe('storeText', () => {
  it('says what a configured store holds', () => {
    expect(storeText(STORE)).toBe('1 day stored, 1.00 GiB of 800 GiB')
  })

  it('names why a store is not configured', () => {
    expect(storeText({ ...STORE, configured: false, budget_gib: null })).toBe(
      'No budget is set: every day replays from the archive',
    )
    expect(storeText({ ...STORE, configured: false })).toBe(
      "The store's folder is not configured: every day replays from the archive",
    )
  })
})

describe('enforcedText', () => {
  it('names only what happened', () => {
    expect(enforcedText({ used_bytes: 0, evicted: [], pinned: [] })).toBe('0 B used')
    expect(enforcedText({ used_bytes: 1024, evicted: ['2026-10-29'], pinned: [] })).toBe(
      '1.00 KiB used, evicted 2026-10-29',
    )
  })
})
