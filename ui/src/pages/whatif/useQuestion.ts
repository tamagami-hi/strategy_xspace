import { useState } from 'react'
import { type Question, type WhatIfAddress, addressKey } from '../../whatif/address'

const FIRST_MINUTE = '09:45'

function questionIn(address: WhatIfAddress, kept: Question | null, first: string): Question {
  const { underlying, date, minute, source } = address
  if (underlying === undefined && kept !== null) {
    return kept
  }
  return { underlying: underlying ?? first, date: date ?? '', minute: minute ?? FIRST_MINUTE, source: source ?? 'candles' }
}

export function useQuestion(address: WhatIfAddress, kept: Question | null, first: string) {
  const key = `${addressKey(address)} ${first}`
  const [seen, setSeen] = useState(key)
  const [question, setQuestion] = useState(() => questionIn(address, kept, first))
  if (seen !== key) {
    setSeen(key)
    setQuestion(questionIn(address, kept, first))
  }
  return [question, setQuestion] as const
}
