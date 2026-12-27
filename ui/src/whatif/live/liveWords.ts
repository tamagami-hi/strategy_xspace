import type { LiveSnapshot, LiveStatus, LiveUnderlying, LiveWait } from '../../api/types/live'
import { countText, counted } from '../../format/counts'
import { istSeconds, istTime } from '../../format/time'

export const FIRST_MINUTE_WAITS = 'The first picture comes when the first whole minute has ended.'
export const NOT_KEPT = 'No live data is kept for an index yet.'
export const UNREAD = 'Where the live data stands could not be read.'
export const READING = 'Reading where the live data stands…'
export const WHAT_LIVE_DOES =
  'Once a minute, What if draws 2,000 ways the rest of today could go, made of real past days, and prices the options on each of them. It does not say which of them comes.'

const SECOND_MS = 1_000
const MINUTE_S = 60
const NAMED_MINUTES = 3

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
  no_file: "the recorder's file is not there",
}
const NOT_SET_UP = 'not_set_up'

function reasonText(reason: string) {
  return REASONS[reason] ?? reason.replaceAll('_', ' ')
}

function offWords({ missing_settings: missing, unusable_settings: unusable }: LiveStatus) {
  const count = missing.length > 0 ? missing.length : unusable.length
  const wrong = missing.length > 0 ? (count === 1 ? 'is missing' : 'are missing') : 'cannot be used'
  return `Live data is off: ${counted(count, 'settings')} ${wrong}.`
}

function waitWords({ waiting_for: awaited, expected_ts: due, reason }: LiveStatus) {
  const waits = awaited === null ? 'Waiting for live data' : WAITS[awaited]
  const by = due === null ? '' : `, due at ${istTime(due)}`
  return `${waits}${by}.${reason === null ? '' : ` The last try failed: ${reasonText(reason)}.`}`
}

export function standWords(status: LiveStatus): string {
  const { state, reason, since_ts: since, closes_ts: closes } = status
  switch (state) {
    case 'off':
      return offWords(status)
    case 'no_session':
      return reason === 'hours_unknown'
        ? "Today's trading hours are not known, so there is no live data."
        : 'The exchange is shut today, so there is no live data.'
    case 'waiting':
      return waitWords(status)
    case 'live':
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

export function priceWords({ now_ts: now, last_price: last, reason }: LiveStatus): string | null {
  if (last === null) {
    return null
  }
  const why = last.from === 'file' && reason !== null && reason !== NOT_SET_UP ? `: ${reasonText(reason)}` : ''
  const from = last.from === 'line' ? 'from the line' : `from the recorder's file${why}`
  return `Last price at ${istSeconds(last.ts)}, ${ageText(now - last.ts)} old, ${from}.`
}

export function settingsWaitedFor({ missing_settings: missing, unusable_settings: unusable }: LiveStatus) {
  return [
    ...missing.map((name) => ({ name, wrong: 'is missing' })),
    ...unusable.map(({ name, why }) => ({ name, wrong: `cannot be used: ${why}` })),
  ]
}

export function notSetUpWords(status: LiveStatus, isAdmin: boolean): string | null {
  const names = settingsWaitedFor(status).map((each) => each.name)
  return isAdmin && status.state === 'live' && status.reason === NOT_SET_UP
    ? `The app's own line to Zerodha is not set up yet: ${names.join(', ')}.`
    : null
}

export function missingWords({ missing_minutes: missing }: LiveUnderlying): string | null {
  const last = missing.at(-1)
  if (last === undefined) {
    return null
  }
  const said = `${counted(missing.length, 'minutes')} ${missing.length === 1 ? 'is' : 'are'} missing`
  return missing.length > NAMED_MINUTES ? `${said}, the last one ${istTime(last)}.` : `${said}: ${missing.map(istTime).join(', ')}.`
}

export function snapshotWords({ date, archive }: Pick<LiveSnapshot, 'date' | 'archive'>): string[] {
  const stands = `This is a snapshot of ${date}.`
  if (archive === null) {
    return [stands]
  }
  const { minutes_compared: compared, minutes_differ: differ } = archive
  const against =
    differ === 0
      ? `All its ${counted(compared, 'minutes')} are the same in the archive.`
      : `${countText(differ)} of its ${counted(compared, 'minutes')} ${differ === 1 ? 'differs' : 'differ'} from the archive.`
  return [`${stands} The replay of this day is ready.`, against]
}
