import type { SpecialSessions } from '../../api/types'
import { Choose } from '../../builder/fields'

export const SPECIAL_CHOICES = [
  ['include', 'Include'],
  ['leave_out', 'Leave out'],
] as const

export const SPECIAL_NOTE =
  'A special session is a day the admin entered with hours of its own, such as Muhurat. Left out, such a day is a filtered day named special_sessions.'

export function SpecialSessionsField({
  value,
  onChange,
}: {
  value: SpecialSessions
  onChange: (value: SpecialSessions) => void
}) {
  return <Choose label="Special sessions" value={value} options={SPECIAL_CHOICES} onChange={onChange} />
}
