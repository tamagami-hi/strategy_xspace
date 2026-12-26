import type { WhatIfOffer } from '../api/types/whatif'
import { trustText } from './turnWords'

export function pricesTrustText(offer: WhatIfOffer) {
  const { paths, prices } = offer.marks
  if (paths !== true || prices === true) {
    return trustText(offer)
  }
  return prices === false ? "The rule's prices have not passed their test." : "Not tested yet: the rule's prices have not been held against real ones."
}
