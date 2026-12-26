const PPB_PER_PERCENT = 10_000_000
const PERCENT_PLACES = 7
const RATE_PLACES = 2

export function percentOfPpb(ppb: number) {
  const whole = Math.trunc(ppb / PPB_PER_PERCENT)
  const fraction = String(Math.abs(ppb) % PPB_PER_PERCENT)
    .padStart(PERCENT_PLACES, '0')
    .replace(/0+$/, '')
  return fraction === '' ? String(whole) : `${whole}.${fraction}`
}

export function rateOfPpb(ppb: number) {
  const [whole, places = ''] = percentOfPpb(ppb).split('.')
  return `${whole}.${places.padEnd(RATE_PLACES, '0')}%`
}

export function vixText(valueX100: number) {
  return (valueX100 / 100).toFixed(2)
}
