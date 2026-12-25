import type { Me, Reminder } from '../../api/types'
import type { HolidaysHeld, ToDo } from '../../api/types/toDo'
import { percentOfPpb } from '../../format/numbers'
import { kindText, ratioText } from '../../format/splits'
import type { AdminPath } from '../admin/adminPages'
import { failedText } from '../admin/LotRefreshLine'
import { importFailedText } from '../admin/RateImport'
import { reminderText } from '../admin/RateReminder'
import { risesRow, splitRow } from '../admin/shownRow'

export interface Task {
  key: string
  text: string
  to: AdminPath
  row?: string
}

const STOCKS_NAMED = 3

function stocksText(symbols: readonly string[]) {
  const more = symbols.length - STOCKS_NAMED
  const named = more > 0 ? [...symbols.slice(0, STOCKS_NAMED), `${more} more`] : symbols
  const last = named[named.length - 1]
  return named.length === 1 ? last : `${named.slice(0, -1).join(', ')} and ${last}`
}

function holidaysText(year: number, exchanges: readonly HolidaysHeld[]) {
  const none = exchanges.filter((each) => each.held === 0).map((each) => each.exchange)
  const few = exchanges.filter((each) => each.held > 0)
  return [
    ...few.map(({ exchange, held, year_before: before }) => `${exchange} has ${held}, against ${before} in ${year - 1}`),
    ...(none.length === 0 ? [] : [`${none.join(' and ')} ${none.length === 1 ? 'has' : 'have'} none yet`]),
  ].join('; ')
}

function toDoTask(item: ToDo): Task | null {
  switch (item.kind) {
    case 'split_to_confirm': {
      const { id, symbol, first_day: day, event } = item.split
      return {
        key: `split:${id}`,
        text: `Confirm the ${event ? kindText(item.split) : ratioText(item.split)} of ${symbol}, first day ${day}`,
        to: '/admin/costs/splits',
        row: splitRow(id),
      }
    }
    case 'lot_rises':
      return {
        key: `rises:${item.day}`,
        text: `The ${item.symbols.length === 1 ? 'lot' : 'lots'} of ${stocksText(item.symbols)} rose in NSE's file of ${item.day}, and no row explains it. It may be a rights issue, a split or bonus, or NSE's own revision: look at the exchange's notice`,
        to: '/admin/costs/splits',
        row: risesRow(item.day),
      }
    case 'holidays_missing':
      return {
        key: `holidays:${item.year}`,
        text: `Enter the exchange holidays of ${item.year}: ${holidaysText(item.year, item.exchanges)}`,
        to: '/admin/holidays',
      }
    case 'rate_change_undated':
      return {
        key: `undated:${item.last_week_before}:${item.rate_ppb}`,
        text: `Enter the repo rate change to ${percentOfPpb(item.rate_ppb)}%: RBI moved it between ${item.last_week_before} and ${item.first_week_at_rate}, and its figures do not give the day`,
        to: '/admin/rates',
      }
    case 'charges_to_check':
      return {
        key: `charges:${item.from}`,
        text: `Look at the charges of ${item.exchanges.join(' and ')}: they usually change on 1 April and 1 October, and no row from ${item.from} to ${item.to} is entered yet`,
        to: '/admin/costs/charges',
      }
    default:
      return null
  }
}

function reminderTask(reminder: Reminder, now: number): Task | null {
  const key = reminder.kind
  switch (reminder.kind) {
    case 'risk_free_rate_stale':
      return { key, text: reminderText(reminder.last_entered_ts, reminder.last_fetched_ts, now), to: '/admin/rates' }
    case 'lot_refresh_failed':
      return { key, text: `The lot refresh ${failedText(reminder.failed_ts, reminder.error)}`, to: '/admin/lot-days' }
    case 'rate_import_failed':
      return { key, text: `The rate import ${importFailedText(reminder.failed_ts, reminder.error)}`, to: '/admin/rates' }
    default:
      return null
  }
}

export function tasksOf(me: Me | undefined, now: number): Task[] {
  if (me?.user.role !== 'admin') {
    return []
  }
  const every = [...(me.to_do ?? []).map(toDoTask), ...me.reminders.map((each) => reminderTask(each, now))]
  return every.filter((task) => task !== null)
}
