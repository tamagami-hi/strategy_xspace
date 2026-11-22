const SECONDS_PER_MINUTE = 60
const MINUTES_PER_HOUR = 60

function twoDigits(value: number) {
  return String(value).padStart(2, '0')
}

export function spanText(span: number) {
  const seconds = Math.round(span)
  const minutes = Math.floor(seconds / SECONDS_PER_MINUTE)
  const hours = Math.floor(minutes / MINUTES_PER_HOUR)
  if (hours > 0) {
    return `${hours} h ${twoDigits(minutes % MINUTES_PER_HOUR)} min`
  }
  return minutes > 0 ? `${minutes} min ${twoDigits(seconds % SECONDS_PER_MINUTE)} s` : `${seconds} s`
}
