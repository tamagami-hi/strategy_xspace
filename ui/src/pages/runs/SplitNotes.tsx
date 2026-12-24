import { useCatalogue } from '../../api/queries/runs'
import type { Range } from '../../api/queries/strategies'
import { rangeProblem } from './setup'
import { SetupWarning } from './SetupSection'
import { type SplitVersion, splitNotes } from './splitNotes'

export function SplitNotes({
  version,
  range,
  includeUntrusted,
}: {
  version: SplitVersion | undefined
  range: Range | null
  includeUntrusted: boolean
}) {
  const asked = rangeProblem(range) === null ? range : null
  const catalogue = useCatalogue(asked, includeUntrusted)
  return splitNotes(catalogue.data, version, asked).map((note) => <SetupWarning key={note}>{note}</SetupWarning>)
}
