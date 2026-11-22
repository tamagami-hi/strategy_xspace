export function keptFor(subject: unknown) {
  return <T>(previous: T | undefined, previousQuery?: { queryKey: readonly unknown[] }) =>
    previousQuery?.queryKey[1] === subject ? previous : undefined
}
