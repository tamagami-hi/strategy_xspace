const IST = 'Asia/Kolkata'

const clock = new Intl.DateTimeFormat('en-GB', { timeZone: IST, hour: '2-digit', minute: '2-digit', hourCycle: 'h23' })

export function istTime(ts: number) {
  return clock.format(ts)
}
