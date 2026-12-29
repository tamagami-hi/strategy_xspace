import { describe, expect, it } from 'vitest'
import type { LivePrices, LiveStatus } from '../../../src/api/types/live'
import { missingWords, notesCount, priceWords, settingsWords, snapshotWords, standWords, warningWords } from '../../../src/whatif/live/liveWords'
import { CLOSED, FROM_THE_FILE, LIVE, NO_SESSION, OFF, STOPPED, WAITING, at, snapshot, underlying } from './statuses'

describe('where the live data stands, in words', () => {
  it.each<[LiveStatus, string]>([
    [OFF, 'Live data is off.'],
    [{ ...WAITING, waiting_for: 'open', expected_ts: at('09:15'), reason: 'not_set_up' }, "Waiting for the first price in the recorder's file, due at 09:15."],
    [FROM_THE_FILE, "Prices come from the recorder's file."],
    [NO_SESSION, 'The exchange is shut today, so there is no live data.'],
    [{ ...NO_SESSION, reason: 'hours_unknown' }, "Today's trading hours are not known, so there is no live data."],
    [WAITING, "Waiting for the day's access token, due at 08:32."],
    [{ ...WAITING, expected_ts: null, reason: 'no_token_yet' }, "Waiting for the day's access token. The last try failed: the token service has no token yet."],
    [{ ...WAITING, waiting_for: 'list', expected_ts: null }, "Waiting for the day's list of contracts."],
    [{ ...WAITING, waiting_for: 'line', expected_ts: at('09:10') }, "Waiting for the connection to the exchange's prices, due at 09:10."],
    [{ ...LIVE, state: 'waiting', waiting_for: 'line', reason: 'line_lost' }, "Waiting for the connection to the exchange's prices. The last try failed: the connection to the exchange broke off."],
    [{ ...WAITING, waiting_for: 'open', expected_ts: at('09:15') }, 'Connected. Waiting for the first price, due at 09:15.'],
    [LIVE, 'Live since 09:10.'],
    [STOPPED, 'Live data has stopped: the connection to the exchange broke off.'],
    [{ ...STOPPED, reason: 'a_word_of_tomorrow' }, 'Live data has stopped: a word of tomorrow.'],
    [{ ...STOPPED, reason: null }, 'Live data has stopped, and the server gives no reason.'],
    [CLOSED, 'The market closed at 15:30. Live data is shut for today.'],
  ])('%# are said in one sentence', (status, words) => {
    expect(standWords(status)).toBe(words)
  })

  it('names the last price with its age and where it came from', () => {
    expect(priceWords(LIVE)).toBe('Last price at 09:45:08, 2 seconds old, from the line.')
    expect(priceWords({ ...LIVE, now_ts: at('09:45:09'), last_price: { ts: at('09:45:08'), from: 'file' }, reason: 'line_lost' })).toBe(
      "Last price at 09:45:08, 1 second old, from the recorder's file: the connection to the exchange broke off.",
    )
    expect(priceWords({ ...LIVE, last_price: { ts: at('09:45:08'), from: 'file' }, reason: 'line_late' })).toBe(
      "Last price at 09:45:08, 2 seconds old, from the recorder's file: the prices that the line brings are too old to be used.",
    )
    expect(priceWords({ ...LIVE, last_price: { ts: at('09:45:08'), from: 'file' } })).toBe("Last price at 09:45:08, 2 seconds old, from the recorder's file.")
    expect(priceWords({ ...LIVE, now_ts: at('09:48:20') })).toBe('Last price at 09:45:08, 3 minutes old, from the line.')
    expect(priceWords({ ...LIVE, now_ts: at('09:45:07') })).toBe('Last price at 09:45:08, 0 seconds old, from the line.')
    expect(priceWords({ ...STOPPED, last_price: { ts: at('09:45:08'), from: 'file' }, reason: 'no_file' })).toBe("Last price at 09:45:08, 2 seconds old, from the recorder's file.")
    expect(priceWords(WAITING)).toBeNull()
  })

  it('says once that prices come from the file where the own line is not set up, and counts the settings', () => {
    expect(priceWords(FROM_THE_FILE)).toBe('Last price at 09:45:08, 2 seconds old.')
    expect(settingsWords(FROM_THE_FILE)).toBe('2 settings are missing.')
    expect(settingsWords({ ...OFF, missing_settings: ['SSP_LIVE_TOKEN_URL'] })).toBe('1 setting is missing.')
    const unusable = [{ name: 'SSP_LIVE_TOKEN_TOTP_SEED', why: 'it is not base32' }]
    expect(settingsWords({ ...OFF, missing_settings: [], unusable_settings: unusable })).toBe('1 setting cannot be used.')
    expect(settingsWords({ ...OFF, unusable_settings: unusable })).toBe('2 settings are missing, 1 cannot be used.')
    expect(settingsWords(LIVE)).toBeNull()
  })

  it.each([
    ['list_downloaded', 'NFO', "The recorder's list of NSE's options was not there in the morning, so Zerodha's own is used."],
    ['list_missing', 'BFO', "No list of BSE's options was to be had, so their prices come from the recorder's file alone."],
    ['list_missing', 'NSE', "No list of NSE's indices was to be had, so their prices come from the recorder's file alone."],
    ['not_listed', 'SENSEX', "The day's lists do not name SENSEX or its options, so the app's own line does not bring them."],
    ['too_many_instruments', 'BANKNIFTY', "BANKNIFTY is left out of the app's own line: with it there would be more contracts than may be asked for."],
    ['line_error', 'Unauthorized subscription', 'Zerodha sent an error over the line: Unauthorized subscription.'],
    ['no_holidays', '2027', 'No holidays of 2027 are entered, so the days left to an expiry in that year are not sure.'],
    ['a_new_one', 'NIFTY', 'A new one: NIFTY.'],
  ])('says what is worth knowing and stops nothing: %s of %s', (name, of, words) => {
    expect(warningWords({ name, of })).toBe(words)
  })

  it('counts them beside the settings', () => {
    const warnings = [{ name: 'no_holidays', of: '2027' }]
    expect(notesCount(LIVE)).toBeNull()
    expect(notesCount({ ...LIVE, warnings })).toBe('1 note.')
    expect(notesCount({ ...LIVE, warnings: [...warnings, { name: 'not_listed', of: 'SENSEX' }] })).toBe('2 notes.')
  })

  it('counts the missing minutes and names up to three of them', () => {
    const missing = (...clocks: string[]) => missingWords(underlying('NIFTY', { missing_minutes: clocks.map(at) }))
    expect(missing()).toBeNull()
    expect(missing('09:31')).toBe('1 minute is missing: 09:31.')
    expect(missing('09:31', '09:32', '10:07')).toBe('3 minutes are missing: 09:31, 09:32, 10:07.')
    expect(missing('09:31', '09:32', '10:07', '10:08')).toBe('4 minutes are missing, the last one 10:08.')
  })

  it('calls the last picture a snapshot, and says more only when the archive holds the day', () => {
    expect(snapshotWords(snapshot())).toEqual(['This is a snapshot of 2021-02-01.'])
    expect(snapshotWords(snapshot({ archive: { minutes_compared: 375, minutes_differ: 2, prices: null } }))).toEqual([
      'This is a snapshot of 2021-02-01. The replay of this day is ready.',
      '2 of its 375 minutes differ from the archive.',
    ])
    expect(snapshotWords(snapshot({ archive: { minutes_compared: 375, minutes_differ: 0, prices: null } }))[1]).toBe('All its 375 minutes are the same in the archive.')
    expect(snapshotWords(snapshot({ archive: { minutes_compared: 375, minutes_differ: 1, prices: null } }))[1]).toBe('1 of its 375 minutes differs from the archive.')
  })

  it('says how far the prices lie apart, and names the largest difference', () => {
    const prices = { same: 41_210, within_one_tick: 6, within_five_ticks: 2, beyond: 1, on_one_side_only: 3 }
    const largest = { of: 'call', strike_paise: 2_500_000, minute_ts: at('11:32'), live_x100: 10_150, archive_x100: 10_190 } as const
    const said = (more: Partial<LivePrices> = {}, differ = 2) =>
      snapshotWords(snapshot({ archive: { minutes_compared: 375, minutes_differ: differ, prices: { ...prices, largest, ...more } } }))[2]
    expect(said()).toBe(
      'Of 41,219 prices that both hold, 41,210 are the same, 6 lie within one tick, 2 within five and 1 further apart. 3 prices are on one side only. The largest difference is the 25,000 call at 11:32: 101.50 live, 101.90 in the archive.',
    )
    expect(said({ on_one_side_only: 1, largest: { ...largest, of: 'index', strike_paise: null, live_x100: 2_500_005, archive_x100: 2_500_065 } })).toMatch(
      /1 price is on one side only\. The largest difference is the index at 11:32: 25000\.05 live, 25000\.65 in the archive\.$/,
    )
    expect(said({ on_one_side_only: 1, largest: null })).toMatch(/1 price is on one side only\.$/)
    expect(said({}, 0)).toBeUndefined()
  })
})
