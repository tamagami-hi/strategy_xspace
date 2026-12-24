export const WEEKLY_STARTS: ReadonlyMap<string, string> = new Map([
  ['NIFTY', '2019-02-15'],
  ['SENSEX', '2023-08-07'],
])

export function weeklyStartOf({ kind, name }: { kind: 'index' | 'stock'; name: string }): string | null {
  return kind === 'index' ? (WEEKLY_STARTS.get(name) ?? null) : null
}
