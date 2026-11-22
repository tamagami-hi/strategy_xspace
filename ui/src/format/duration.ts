const SECONDS_PER_MINUTE = 60
const MINUTES_PER_HOUR = 60
const SECONDS_PER_HOUR = SECONDS_PER_MINUTE * MINUTES_PER_HOUR

function twoDigits(value: number) {
  return String(value).padStart(2, '0')
}

export function spanText(span: number) {
  const seconds = Math.round(span)
  if (seconds >= SECONDS_PER_HOUR) {
    const minutes = Math.round(seconds / SECONDS_PER_MINUTE)
    return `${Math.floor(minutes / MINUTES_PER_HOUR)} h ${twoDigits(minutes % MINUTES_PER_HOUR)} min`
  }
  const minutes = Math.floor(seconds / SECONDS_PER_MINUTE)
  return minutes > 0 ? `${minutes} min ${twoDigits(seconds % SECONDS_PER_MINUTE)} s` : `${seconds} s`
}
