import type { LivePrices, LiveSnapshot, LiveStatus, LiveUnderlying, LiveWait, LiveWarning } from '../../api/types/live'
import { countText, counted } from '../../format/counts'
import { strikeText } from '../../format/strike'
import { istSeconds, istTime } from '../../format/time'

export const FIRST_MINUTE_WAITS = 'The first picture comes when the first whole minute has ended.'
export const firstPictureWords = (first: string) => `The first picture comes at ${first}.`
export const CLOSED_TODAY = 'The index has closed, so no new picture is drawn today.'
export const TRIED_AGAIN = 'It is tried again with every whole minute.'
export const NOT_KEPT = 'No live data is kept for an index yet.'
export const BEGAN_ANEW =
  'The live what-if began anew, as after a restart of the app. Added lines and kept pictures of before are gone, and the paths are ranked from its first picture on.'
export const OPENS_LATER = 'What if on this day opens after the last test of the paths.'
export const UNREAD = 'Where the live data stands could not be read.'
export const READING = 'Reading where the live data stands…'
export const WHAT_LIVE_DOES =
  'Once a minute, What if draws thousands of ways the rest of today could go, made of real past days, and prices the options on each of them. It does not say which of them comes.'

const SECOND_MS = 1_000
const MINUTE_S = 60
const NAMED_MINUTES = 3
const HUNDREDTHS = 100

const WAITS: Record<LiveWait, string> = {
  token: "Waiting for the day's access token",
  list: "Waiting for the day's list of contracts",
  line: "Waiting for the connection to the exchange's prices",
  open: 'Connected. Waiting for the first price',
}
const REASONS: Readonly<Record<string, string>> = {
  no_token_yet: 'the token service has no token yet',
  code_already_used: 'the one-time code had been used already',
  bad_request: 'the token service did not understand the request',
  unauthorized: 'the token service refused the key',
  locked: 'the token service is locked',
  rate_limited: 'the token service was asked too often',
  not_configured: 'the token service is not set up',
  unreadable_answer: 'the answer of the token service cannot be read',
  another_account: 'the token service answered for another account',
  unreached: 'the token service was not reached',
  unknown: 'the token service gave a reason this page does not know',
  not_set_up: "the app's own line is not set up",
  no_list: "the day's list of contracts is not there",
  line_refused: 'the exchange refused the connection',
  line_lost: 'the connection to the exchange broke off',
  line_late: 'the prices that the line brings are too old to be used',
  no_file: "the recorder's file is not there",
}
const NOT_SET_UP = 'not_set_up'
const LISTS: Readonly<Record<string, string>> = { NFO: "NSE's options", NSE: "NSE's indices", BFO: "BSE's options" }
const WARNINGS: Readonly<Record<string, (of: string) => string>> = {
  list_downloaded: (of) => `The recorder's list of ${LISTS[of] ?? of} was not there in the morning, so Zerodha's own is used.`,
  list_missing: (of) => `No list of ${LISTS[of] ?? of} was to be had, so their prices come from the recorder's file alone.`,
  not_listed: (of) => `The day's lists do not name ${of} or its options, so the app's own line does not bring them.`,
  too_many_instruments: (of) => `${of} is left out of the app's own line: with it there would be more contracts than may be asked for.`,
  line_error: (of) => `Zerodha sent an error over the line: ${of}.`,
  no_holidays: (of) => `No holidays of ${of} are entered, so the days left to an expiry in that year are not sure.`,
}

function reasonText(reason: string) {
  return REASONS[reason] ?? reason.replaceAll('_', ' ')
}

function waitWords({ waiting_for: awaited, expected_ts: due, reason }: LiveStatus) {
  const by = due === null ? '' : `, due at ${istTime(due)}`
  if (reason === NOT_SET_UP) {
    return `Waiting for the first price in the recorder's file${by}.`
  }
  const waits = awaited === null ? 'Waiting for live data' : WAITS[awaited]
  return `${waits}${by}.${reason === null ? '' : ` The last try failed: ${reasonText(reason)}.`}`
}

export function standWords(status: LiveStatus): string {
  const { state, reason, since_ts: since, closes_ts: closes } = status
  switch (state) {
    case 'off':
      return 'Live data is off.'
    case 'no_session':
      return reason === 'hours_unknown'
        ? "Today's trading hours are not known, so there is no live data."
        : 'The exchange is shut today, so there is no live data.'
    case 'waiting':
      return waitWords(status)
    case 'live':
      if (reason === NOT_SET_UP) {
        return "Prices come from the recorder's file."
      }
      return since === null ? 'Live.' : `Live since ${istTime(since)}.`
    case 'stopped':
      return reason === null ? 'Live data has stopped, and the server gives no reason.' : `Live data has stopped: ${reasonText(reason)}.`
    case 'closed':
      return `The market closed${closes === null ? '' : ` at ${istTime(closes)}`}. Live data is shut for today.`
  }
}

function ageText(ms: number) {
  const seconds = Math.max(0, Math.round(ms / SECOND_MS))
  return seconds < 2 * MINUTE_S ? counted(seconds, 'seconds') : counted(Math.floor(seconds / MINUTE_S), 'minutes')
}

export function priceWords({ state, now_ts: now, last_price: last, reason }: LiveStatus): string | null {
  if (last === null) {
    return null
  }
  const price = `Last price at ${istSeconds(last.ts)}, ${ageText(now - last.ts)} old`
  if (reason === NOT_SET_UP) {
    return `${price}.`
  }
  const why = last.from === 'file' && reason !== null && state !== 'stopped' ? `: ${reasonText(reason)}` : ''
  return `${price}, ${last.from === 'line' ? 'from the line' : `from the recorder's file${why}`}.`
}

export function settingsWaitedFor({ missing_settings: missing, unusable_settings: unusable }: LiveStatus) {
  return [
    ...missing.map((name) => ({ name, wrong: 'is missing' })),
    ...unusable.map(({ name, why }) => ({ name, wrong: `cannot be used: ${why}` })),
  ]
}

export function settingsWords({ missing_settings: missing, unusable_settings: unusable }: LiveStatus): string | null {
  const [lacking, wrong] = [missing.length, unusable.length]
  if (lacking === 0) {
    return wrong === 0 ? null : `${counted(wrong, 'settings')} cannot be used.`
  }
  return `${counted(lacking, 'settings')} ${lacking === 1 ? 'is' : 'are'} missing${wrong === 0 ? '' : `, ${countText(wrong)} cannot be used`}.`
}

export function warningWords({ name, of }: LiveWarning): string {
  const words = name.replaceAll('_', ' ')
  return WARNINGS[name]?.(of) ?? `${words.charAt(0).toUpperCase()}${words.slice(1)}: ${of}.`
}

export function notesCount({ warnings }: LiveStatus): string | null {
  return warnings.length === 0 ? null : `${counted(warnings.length, 'notes')}.`
}

export function missingWords({ missing_minutes: missing }: LiveUnderlying): string | null {
  const last = missing.at(-1)
  if (last === undefined) {
    return null
  }
  const said = `${counted(missing.length, 'minutes')} ${missing.length === 1 ? 'is' : 'are'} missing`
  return missing.length > NAMED_MINUTES ? `${said}, the last one ${istTime(last)}.` : `${said}: ${missing.map(istTime).join(', ')}.`
}

function largestWords({ of, strike_paise: strike, minute_ts: minute, live_x100: live, archive_x100: archived }: NonNullable<LivePrices['largest']>) {
  const name = { index: 'the index', india_vix: 'India VIX', call: 'call', put: 'put' }[of]
  const named = strike === null ? name : `the ${strikeText(strike)} ${name}`
  return `The largest difference is ${named} at ${istTime(minute)}: ${(live / HUNDREDTHS).toFixed(2)} live, ${(archived / HUNDREDTHS).toFixed(2)} in the archive.`
}

function pricesWords(prices: LivePrices) {
  const { same, within_one_tick: one, within_five_ticks: five, beyond, on_one_side_only: alone, largest } = prices
  const held = counted(same + one + five + beyond, 'prices')
  const said = `Of ${held} that both hold, ${countText(same)} are the same, ${countText(one)} lie within one tick, ${countText(five)} within five and ${countText(beyond)} further apart.`
  const only = alone === 0 ? [] : [`${counted(alone, 'prices')} ${alone === 1 ? 'is' : 'are'} on one side only.`]
  return [said, ...only, ...(largest === null ? [] : [largestWords(largest)])].join(' ')
}

export function snapshotWords({ date, archive }: Pick<LiveSnapshot, 'date' | 'archive'>): string[] {
  const stands = `This is a snapshot of ${date}.`
  if (archive === null) {
    return [stands]
  }
  const { minutes_compared: compared, minutes_differ: differ, prices } = archive
  const against =
    differ === 0
      ? `All its ${counted(compared, 'minutes')} are the same in the archive.`
      : `${countText(differ)} of its ${counted(compared, 'minutes')} ${differ === 1 ? 'differs' : 'differ'} from the archive.`
  const apart = differ === 0 || prices === null ? [] : [pricesWords(prices)]
  return [`${stands} The replay of this day is ready.`, against, ...apart]
}
