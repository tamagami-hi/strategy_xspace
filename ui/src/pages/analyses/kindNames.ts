const KIND_NAMES: Record<string, string> = {
  full: 'the full suite',
  validation: 'validation',
  monte_carlo: 'Monte Carlo',
  regimes: 'regimes',
  attribution: 'P&L attribution',
  smile: 'the smile',
}

export function kindName(kind: string) {
  return KIND_NAMES[kind] ?? kind
}

export function kindTitle(kind: string) {
  const name = kindName(kind)
  return `${name.charAt(0).toUpperCase()}${name.slice(1)}`
}
