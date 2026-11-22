const VIEW_AT = 3

export function keptFor(subject: unknown, view?: string) {
  return <T>(previous: T | undefined, previousQuery?: { queryKey: readonly unknown[] }) =>
    previousQuery?.queryKey[1] === subject && (view === undefined || previousQuery?.queryKey[VIEW_AT] === view)
      ? previous
      : undefined
}
