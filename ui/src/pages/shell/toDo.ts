import type { Me, Reminder } from '../../api/types'
import type { ToDo } from '../../api/types/toDo'
import { percentOfPpb } from '../../format/numbers'
import { ratioText } from '../../format/splits'
import type { AdminPath } from '../admin/adminPages'
import { failedText } from '../admin/LotRefreshLine'
import { importFailedText } from '../admin/RateImport'
import { reminderText } from '../admin/RateReminder'

export interface Task {
  key: string
  text: string
  to: AdminPath
}

function toDoTask(item: ToDo): Task | null {
  switch (item.kind) {
    case 'split_to_confirm': {
      const { symbol, first_day: day } = item.split
      return {
        key: `split:${symbol}:${day}`,
        text: `Confirm the ${ratioText(item.split)} of ${symbol}, first day ${day}`,
        to: '/admin/costs/splits',
      }
    }
    case 'lot_rise':
      return {
        key: `rise:${item.symbol}:${item.day}`,
        text: `${item.symbol}'s lot rose from ${item.was} to ${item.lot} in NSE's file of ${item.day}. It may be a rights issue: enter it if the exchange's notice says so`,
        to: '/admin/costs/splits',
      }
    case 'holidays_missing':
      return {
        key: `holidays:${item.year}`,
        text: `Enter the exchange holidays of ${item.year}: ${item.exchanges.join(' and ')} ${item.exchanges.length === 1 ? 'has' : 'have'} none yet`,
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
        text: `Look at the charges: they usually change on 1 April and 1 October, and no row from ${item.from} on is entered yet`,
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
