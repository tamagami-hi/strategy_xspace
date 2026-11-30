const WORDS: Record<string, string | null> = {
  legs: 'leg',
  lazy_legs: 'lazy leg',
  risk: null,
  stop_loss: 'stop-loss',
  trailing: 'the steps',
  x: 'the move that counts a step',
  y: 'how far the stop moves',
  x_paise: 'the move that counts a step',
  y_paise: 'how far the stop moves',
  timed_trailing: 'start only after',
  start_after: null,
  lock_and_trail: 'the lock',
  lock_at_paise: 'the profit that starts it',
  lock_profit_paise: 'the profit kept',
  trail_every_paise: 'every further profit',
  trail_by_paise: 'the extra profit kept',
  overall_risk: 'overall risk',
  overall_reentry: 'overall re-entry',
  reentry: 're-entry',
  max_count: 'count',
  check_on: 'checked on',
  hybrid_stop_loss: 'the hybrid stop',
  leg_settings: 'leg settings',
  trail_to_breakeven: "stops to entry when a leg's stop is hit",
  exit_conditions: 'exit condition',
  expr: 'expression',
  sides: 'side',
  open: 'leg',
  parameters: 'parameter',
}

const NAMED_BY_NEXT = new Set(['parameters'])
const INDEX = /^\d+$/

function wordsOf(segment: string) {
  return Object.hasOwn(WORDS, segment) ? WORDS[segment] : segment.replace(/_paise$/, '').replaceAll('_', ' ')
}

function joined(parts: readonly string[], segment: string, previous: string | undefined) {
  const last = parts[parts.length - 1]
  if (last !== undefined && (INDEX.test(segment) || (previous !== undefined && NAMED_BY_NEXT.has(previous)))) {
    const shown = INDEX.test(segment) ? String(Number(segment) + 1) : segment
    return [...parts.slice(0, -1), `${last} ${shown}`]
  }
  const words = wordsOf(segment)
  return words === null ? parts : [...parts, words]
}

export function pathWords(path: string | undefined): string {
  const segments = (path ?? '').split('/').filter((segment) => segment !== '')
  const parts = segments.reduce<readonly string[]>((done, segment, index) => joined(done, segment, segments[index - 1]), [])
  if (parts.length === 0) {
    return 'The document'
  }
  const [first, ...rest] = parts
  return [`${first.charAt(0).toUpperCase()}${first.slice(1)}`, ...rest].join(', ')
}
