import type { ReactNode } from 'react'
import { FailedRead } from './FailedRead'
import { ReadAgain, type Reread, wasRead } from './ReadAgain'

export function failedFirst(query: Reread) {
  return query.isError && !wasRead(query)
}

export function ReadFailure({
  what,
  query,
  alone,
}: {
  what: string
  query: Reread
  alone?: (error: Error) => ReactNode
}) {
  if (!query.isError || query.error === null) {
    return null
  }
  if (wasRead(query)) {
    return <ReadAgain what={what} query={query} />
  }
  return alone ? alone(query.error) : <FailedRead what={what} error={query.error} />
}
