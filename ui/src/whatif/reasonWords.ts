import type { Missing, WhatIfReason } from '../api/types/whatif'

const WORDS: Partial<Record<WhatIfReason, string>> = {
  no_smile: 'no option around the index traded at this minute',
  no_index: 'the index has no price at this minute',
  prices_not_passed: "the rule's prices have not passed their test",
  not_judged_yet: 'it has not been held against past days yet',
  paths_not_judged_yet: 'the paths have not been held against past days yet',
  part_of_the_settlement_is_known: 'in the last half hour part of the settlement is known',
}

export function reasonWords(reason: WhatIfReason | undefined) {
  return reason === undefined ? 'the answer gives no reason' : (WORDS[reason] ?? reason.replaceAll('_', ' '))
}

export function whyMissing(missing: Missing, field: string) {
  return reasonWords(missing[field])
}
