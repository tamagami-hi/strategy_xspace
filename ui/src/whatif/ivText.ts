const PERCENT = 100

export function ivText(iv: number) {
  return `${(iv * PERCENT).toFixed(1)}%`
}
