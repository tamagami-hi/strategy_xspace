export interface Read {
  isLoading: boolean
  isFetched: boolean
}

export function isFirstRead(query: Read) {
  return query.isLoading && !query.isFetched
}
