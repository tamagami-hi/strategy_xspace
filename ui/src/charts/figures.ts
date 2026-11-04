export function token(name: string) {
  return getComputedStyle(document.documentElement).getPropertyValue(name).trim()
}

export const COMPACT_MARGIN = { l: 48, r: 16, t: 16, b: 40 }
