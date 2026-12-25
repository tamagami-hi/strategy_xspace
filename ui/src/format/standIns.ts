const STOOD_IN = ['Stand-in lot size: ', 'Stand-in charge: ', 'Stand-in charges: ']
const NO_LOT = 'No lot size for '

function starts(label: string, words: readonly string[]) {
  return words.some((each) => label.startsWith(each))
}

export function isStandIn(label: string) {
  return starts(label, [...STOOD_IN, NO_LOT])
}

export function standInsIn(labels: readonly string[] | undefined): string[] {
  return (labels ?? []).filter(isStandIn)
}

export function standInsHead(notes: readonly string[], isRun: boolean) {
  if (!notes.some((note) => starts(note, STOOD_IN))) {
    return 'Some of these dates have no lot size of their own, and none could stand in for it.'
  }
  const used = isRun ? 'were used' : 'will be used'
  return `Some of these dates have no lot size or charge of their own, so the nearest ones entered ${used}.`
}

const DAY = String.raw`\d{4}-\d\d-\d\d`
const SERVED = new RegExp(`^(.*?, )(used for )?(?:the contract expiring|contracts expiring|the day|the days) (${DAY})(?: to (${DAY}))?((?:[;:].*)?)$`)

interface Served {
  before: string
  isDays: boolean
  from: string
  to: string
  after: string
}

function servedBy(note: string): Served | null {
  const found = SERVED.exec(note)
  if (found === null) {
    return null
  }
  const [, row, used = '', from, to = from, after] = found
  const before = `${row}${used}`
  return { before, isDays: note.startsWith('the day', before.length), from, to, after }
}

function sentenceOf({ before, isDays, from, to, after }: Served) {
  const [one, many] = isDays ? ['the day', 'the days'] : ['the contract expiring', 'contracts expiring']
  return `${before}${from === to ? `${one} ${from}` : `${many} ${from} to ${to}`}${after}`
}

function spread(one: Served, other: Served | null | undefined): Served {
  const dates = [one.from, one.to, ...(other ? [other.from, other.to] : [])].sort()
  return { ...one, from: dates[0], to: dates[dates.length - 1] }
}

export function joinedStandIns(notes: readonly string[]): string[] {
  const held = new Map<string, Served | null>()
  for (const note of notes) {
    const served = servedBy(note)
    const key = served === null ? note : `${served.before}…${served.after}`
    held.set(key, served && spread(served, held.get(key)))
  }
  return [...held].map(([key, served]) => (served === null ? key : sentenceOf(served)))
}
