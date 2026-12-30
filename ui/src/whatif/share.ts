const LEAST_BIG_REM = 27
const LEAST_COLUMN_REM = 21
const DIVIDER_REM = 0.75
const HALF_THE_DIVIDER_REM = DIVIDER_REM / 2
const WHOLE = 100
const HUNDREDTHS = 100

export const FIRST_SHARE = 50
export const STACKED_BELOW_REM = LEAST_BIG_REM + DIVIDER_REM + LEAST_COLUMN_REM

export function heldShare(share: number, widthRem: number) {
  const least = ((LEAST_BIG_REM + HALF_THE_DIVIDER_REM) / widthRem) * WHOLE
  const most = (1 - (LEAST_COLUMN_REM + HALF_THE_DIVIDER_REM) / widthRem) * WHOLE
  return Math.round(Math.max(Math.min(share, most), least) * HUNDREDTHS) / HUNDREDTHS
}
