import { ApiError } from './client'

const NOT_FOUND = 404

export function isGone(error: Error | null) {
  return error instanceof ApiError && error.status === NOT_FOUND
}
