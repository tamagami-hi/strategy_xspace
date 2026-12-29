import type { Trusted, WhatIfOffer } from '../api/types/whatif'
import type { ChartSource } from '../replay/charts/source'

const NOT_PASSED = 'Test not passed'

export function trustOf({ paths, prices }: Pick<WhatIfOffer['marks'], 'paths' | 'prices'>, { kind }: Pick<ChartSource, 'kind'>): Trusted {
  const needed = kind === 'spot' ? [paths] : [paths, prices]
  if (needed.includes(false)) {
    return false
  }
  return needed.every((each) => each === true) ? true : null
}

export function trustNote(trusted: Trusted) {
  return trusted === false ? [NOT_PASSED] : []
}
