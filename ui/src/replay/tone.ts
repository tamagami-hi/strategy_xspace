export type Tone = 'gain' | 'loss'

export function toneOf(paise: number | null | undefined): Tone | undefined {
  if (typeof paise !== 'number' || paise === 0) {
    return undefined
  }
  return paise > 0 ? 'gain' : 'loss'
}
