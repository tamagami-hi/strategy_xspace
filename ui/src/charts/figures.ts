const COMPACT_REM = { l: 3, r: 1, t: 1, b: 2.5 }

export interface Margin {
  l: number
  r: number
  t: number
  b: number
}

export function rootFontPixels(): number {
  return Number.parseFloat(getComputedStyle(document.documentElement).fontSize)
}

export function compactMargin(topRem: number = COMPACT_REM.t): Margin {
  const rem = rootFontPixels()
  return { l: COMPACT_REM.l * rem, r: COMPACT_REM.r * rem, t: topRem * rem, b: COMPACT_REM.b * rem }
}

export function plotlyScale(colours: readonly string[]): [number, string][] {
  return colours.map((colour, at) => [colours.length > 1 ? at / (colours.length - 1) : 0, colour])
}
