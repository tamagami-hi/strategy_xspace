const DAYS_IN_WEEK = 7
const monthName = new Intl.DateTimeFormat('en-GB', { month: 'long', year: 'numeric', timeZone: 'UTC' })

function partsOf(month: string): [number, number] {
  const [year, index] = month.split('-').map(Number)
  return [year, index]
}

export function monthOf(date: string): string {
  return date.slice(0, 7)
}

export function monthTitle(month: string): string {
  const [year, index] = partsOf(month)
  return monthName.format(Date.UTC(year, index - 1, 1))
}

export function shiftMonth(month: string, by: number): string {
  const [year, index] = partsOf(month)
  return new Date(Date.UTC(year, index - 1 + by, 1)).toISOString().slice(0, 7)
}

export function weeksOf(month: string): (string | null)[][] {
  const [year, index] = partsOf(month)
  const first = new Date(Date.UTC(year, index - 1, 1))
  const length = new Date(Date.UTC(year, index, 0)).getUTCDate()
  const padding = (first.getUTCDay() + DAYS_IN_WEEK - 1) % DAYS_IN_WEEK
  const cells = [
    ...Array.from({ length: padding }, () => null),
    ...Array.from({ length }, (_, day) => `${month}-${String(day + 1).padStart(2, '0')}`),
  ]
  return Array.from({ length: Math.ceil(cells.length / DAYS_IN_WEEK) }, (_, week) =>
    cells.slice(week * DAYS_IN_WEEK, (week + 1) * DAYS_IN_WEEK),
  )
}
