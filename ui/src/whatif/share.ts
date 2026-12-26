const LEAST_BIG_REM = 27
const LEAST_COLUMN_REM = 20
const DIVIDER_REM = 0.75
const WHOLE = 100
const HUNDREDTHS = 100

export const FIRST_SHARE = 70
export const STACKED_BELOW_REM = LEAST_BIG_REM + DIVIDER_REM + LEAST_COLUMN_REM

export function readShare(value: unknown): number | null {
  return typeof value === 'number' && value > 0 && value < WHOLE ? value : null
}

export function heldShare(share: number, widthRem: number) {
  const least = ((LEAST_BIG_REM + DIVIDER_REM) / widthRem) * WHOLE
  const most = (1 - LEAST_COLUMN_REM / widthRem) * WHOLE
  return Math.round(Math.max(Math.min(share, most), least) * HUNDREDTHS) / HUNDREDTHS
}
