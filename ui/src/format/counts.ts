import { UNKNOWN } from './unknown'

const SINGULARS: Record<string, string> = { losses: 'loss', strategies: 'strategy', 'shares and copies': 'share or copy' }
const NOUN_PLURAL_ENDING = /s\b/

export function countText(count: number) {
  return count.toLocaleString('en-IN')
}

export function unitOf(count: number, units: string) {
  return count === 1 ? (SINGULARS[units] ?? units.replace(NOUN_PLURAL_ENDING, '')) : units
}

export function counted(count: number | null, units: string) {
  return count === null ? `${UNKNOWN} ${units}` : `${countText(count)} ${unitOf(count, units)}`
}

export function partOf(part: number, total: number, units: string) {
  return `${countText(part)} of ${counted(total, units)}`
}
