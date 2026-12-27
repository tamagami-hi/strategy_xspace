import { useNavigate } from '@tanstack/react-router'
import { useEffect, useRef } from 'react'
import type { WhatIfOffer } from '../../api/types/whatif'
import { replayStore } from '../../replay/replayStore'
import { type Question, type WhatIfAddress, addressKey, addressOf, sameQuestion } from '../../whatif/address'
import type { BegunWhatIf } from '../../whatif/begun'
import { rememberStart } from '../../whatif/remembered'
import { sourcesOn, whyNoStart } from './startDays'
import { type WhatIf, wouldClose } from './useWhatIf'

export function wholeQuestion({ underlying, date, minute, source }: WhatIfAddress, offer?: WhatIfOffer): Question | null {
  if (underlying === undefined || date === undefined || minute === undefined) {
    return null
  }
  return { underlying, date, minute, source: source ?? (offer && sourcesOn(offer, date).at(0)) ?? 'candles' }
}

export function olderRuleOf({ rule }: WhatIfAddress, offer: WhatIfOffer | undefined) {
  const installed = offer?.rule?.version
  return rule !== undefined && installed !== undefined && rule !== installed ? rule : null
}

function isRunning(begun: BegunWhatIf | null, question: Question, seed: number | undefined) {
  return begun !== null && sameQuestion(begun.question, question) && (seed === undefined || seed === begun.setting.seed)
}

export function useAddress(address: WhatIfAddress, offer: WhatIfOffer | undefined, { begun, start }: Pick<WhatIf, 'begun' | 'start'>, isOn = true) {
  const navigate = useNavigate()
  const handled = useRef<string | null>(null)
  const written = useRef<BegunWhatIf | null>(null)
  useEffect(() => {
    if (!isOn) {
      return
    }
    const key = addressKey(address)
    const asked = wholeQuestion(address, offer)
    const isNew = asked !== null && handled.current !== key && !isRunning(begun, asked, address.seed)
    if (begun !== null && begun !== written.current && !isNew) {
      const next = addressOf(begun.question, begun.setting.seed, begun.setting.rule_version)
      written.current = begun
      handled.current = addressKey(next)
      rememberStart(next)
      void navigate({ to: '/what-if', search: next, replace: true })
      return
    }
    if (!isNew || offer === undefined || offer.underlying !== asked.underlying) {
      return
    }
    handled.current = key
    if (offer.rule !== null && whyNoStart(offer, asked) === null && wouldClose(replayStore.kept(), asked) === null) {
      void start(asked, address.seed, olderRuleOf(address, offer))
    }
  })
}
