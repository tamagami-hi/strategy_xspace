import { isReason, reasonName } from './reasons'

const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i

function isInternalId(key: string, value: unknown) {
  return /(^|_)id$/.test(key) && (typeof value === 'number' || (typeof value === 'string' && UUID.test(value)))
}

function partOf(value: unknown): string {
  if (value === null || value === undefined) {
    return 'none'
  }
  if (Array.isArray(value)) {
    return value.map(partOf).join(', ')
  }
  if (typeof value === 'object') {
    return `(${readableDetail(value)})`
  }
  return typeof value === 'string' && isReason(value) ? reasonName(value) : String(value)
}

function said(key: string, value: unknown) {
  return key === 'reason' && typeof value === 'string' ? reasonName(value) : partOf(value)
}

export function readableDetail(detail: unknown): string {
  if (detail === null || detail === undefined) {
    return ''
  }
  if (typeof detail !== 'object' || Array.isArray(detail)) {
    return partOf(detail)
  }
  return Object.entries(detail)
    .filter(([key, value]) => !isInternalId(key, value))
    .map(([key, value]) => `${key.replaceAll('_', ' ')} ${said(key, value)}`)
    .join('; ')
}

export function isUuid(text: string) {
  return UUID.test(text)
}
