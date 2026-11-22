import { useInstrument } from '../api/queries/replay'
import { instrumentName } from '../format/instrument'
import { UNKNOWN } from '../format/unknown'

export function InstrumentName({ id }: { id: number | null }) {
  const found = useInstrument(id)
  if (id === null) {
    return null
  }
  if (found.error) {
    return UNKNOWN
  }
  return found.data ? instrumentName(found.data) : null
}
