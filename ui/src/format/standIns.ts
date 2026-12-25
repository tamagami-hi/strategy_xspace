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
