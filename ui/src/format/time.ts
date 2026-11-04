const IST = 'Asia/Kolkata'

const clock = new Intl.DateTimeFormat('en-GB', { timeZone: IST, hour: '2-digit', minute: '2-digit', hourCycle: 'h23' })
const seconds = new Intl.DateTimeFormat('en-GB', {
  timeZone: IST,
  hour: '2-digit',
  minute: '2-digit',
  second: '2-digit',
  hourCycle: 'h23',
})
const calendar = new Intl.DateTimeFormat('en-CA', { timeZone: IST, year: 'numeric', month: '2-digit', day: '2-digit' })

export function istTime(ts: number) {
  return clock.format(ts)
}

export function istSeconds(ts: number) {
  return seconds.format(ts)
}

export function istDate(ts: number) {
  return calendar.format(ts)
}

export function istDateTime(ts: number) {
  return `${istDate(ts)} ${istTime(ts)}`
}
