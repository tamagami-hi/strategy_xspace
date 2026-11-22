import { useInstrument } from '../api/queries/replay'
import { instrumentName } from '../format/instrument'
import { UNKNOWN } from '../format/unknown'
import { failedFirst } from '../components/ReadFailure'

export function InstrumentName({ id }: { id: number | null }) {
  const found = useInstrument(id)
  if (id === null) {
    return null
  }
  if (failedFirst(found)) {
    return UNKNOWN
  }
  return found.data ? instrumentName(found.data) : null
}
