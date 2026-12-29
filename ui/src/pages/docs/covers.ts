import { manualsText } from './clipboard'

export function coversText(names: readonly string[]): string {
  const text = manualsText(names.length)
  const listed = `${names.slice(0, -1).join(', ')} and ${names[names.length - 1]}`
  return `${text[0].toUpperCase()}${text.slice(1)}: ${listed}`
}
