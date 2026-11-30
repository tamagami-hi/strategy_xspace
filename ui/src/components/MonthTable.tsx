import type { ReactNode } from 'react'
import { monthTitle, weeksOf } from '../format/months'

const WEEKDAYS = ['Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat', 'Sun']

export interface DayCell {
  label?: string
  className?: string
  content?: ReactNode
}

interface MonthTableProps {
  month: string
  className?: string
  cellOf: (date: string) => DayCell
}

export function MonthTable({ month, className, cellOf }: MonthTableProps) {
  const name = monthTitle(month)
  return (
    <table aria-label={name} className={className}>
      <caption>{name}</caption>
      <thead>
        <tr>
          {WEEKDAYS.map((weekday) => (
            <th key={weekday}>{weekday}</th>
          ))}
        </tr>
      </thead>
      <tbody>
        {weeksOf(month).map((week) => (
          <tr key={week.find((date) => date !== null)}>
            {week.map((date, slot) => {
              if (date === null) {
                return <td key={slot} />
              }
              const { label, className: tone, content } = cellOf(date)
              return (
                <td key={date} aria-label={label} title={label} className={tone}>
                  {content ?? Number(date.slice(-2))}
                </td>
              )
            })}
          </tr>
        ))}
      </tbody>
    </table>
  )
}
