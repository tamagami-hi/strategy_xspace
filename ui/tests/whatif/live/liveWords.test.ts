import { describe, expect, it } from 'vitest'
import type { LiveStatus } from '../../../src/api/types/live'
import { missingWords, priceWords, settingsWords, snapshotWords, standWords } from '../../../src/whatif/live/liveWords'
import { CLOSED, FROM_THE_FILE, LIVE, NO_SESSION, OFF, STOPPED, WAITING, at, snapshot, underlying } from './statuses'

describe('where the live data stands, in words', () => {
  it.each<[LiveStatus, string]>([
    [OFF, 'Live data is off.'],
    [FROM_THE_FILE, "Prices come from the recorder's file."],
    [NO_SESSION, 'The exchange is shut today, so there is no live data.'],
    [{ ...NO_SESSION, reason: 'hours_unknown' }, "Today's trading hours are not known, so there is no live data."],
    [WAITING, "Waiting for the day's access token, due at 08:32."],
    [{ ...WAITING, expected_ts: null, reason: 'no_token_yet' }, "Waiting for the day's access token. The last try failed: the token service has no token yet."],
    [{ ...WAITING, waiting_for: 'list', expected_ts: null }, "Waiting for the day's list of contracts."],
    [{ ...WAITING, waiting_for: 'line', expected_ts: at('09:10') }, "Waiting for the connection to the exchange's prices, due at 09:10."],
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
    expect(priceWords({ ...LIVE, last_price: { ts: at('09:45:08'), from: 'file' } })).toBe("Last price at 09:45:08, 2 seconds old, from the recorder's file.")
    expect(priceWords({ ...LIVE, now_ts: at('09:48:20') })).toBe('Last price at 09:45:08, 3 minutes old, from the line.')
    expect(priceWords({ ...LIVE, now_ts: at('09:45:07') })).toBe('Last price at 09:45:08, 0 seconds old, from the line.')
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

  it('counts the missing minutes and names up to three of them', () => {
    const missing = (...clocks: string[]) => missingWords(underlying('NIFTY', { missing_minutes: clocks.map(at) }))
    expect(missing()).toBeNull()
    expect(missing('09:31')).toBe('1 minute is missing: 09:31.')
    expect(missing('09:31', '09:32', '10:07')).toBe('3 minutes are missing: 09:31, 09:32, 10:07.')
    expect(missing('09:31', '09:32', '10:07', '10:08')).toBe('4 minutes are missing, the last one 10:08.')
  })

  it('calls the last picture a snapshot, and says more only when the archive holds the day', () => {
    expect(snapshotWords(snapshot())).toEqual(['This is a snapshot of 2021-02-01.'])
    expect(snapshotWords(snapshot({ archive: { minutes_compared: 375, minutes_differ: 2 } }))).toEqual([
      'This is a snapshot of 2021-02-01. The replay of this day is ready.',
      '2 of its 375 minutes differ from the archive.',
    ])
    expect(snapshotWords(snapshot({ archive: { minutes_compared: 375, minutes_differ: 0 } }))[1]).toBe('All its 375 minutes are the same in the archive.')
    expect(snapshotWords(snapshot({ archive: { minutes_compared: 375, minutes_differ: 1 } }))[1]).toBe('1 of its 375 minutes differs from the archive.')
  })
})
