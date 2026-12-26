import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { render } from '@testing-library/react'
import { vi } from 'vitest'
import type { ReadingAnswer, WhatIfLineName, WhyMoved } from '../../../src/api/types/whatif'
import type { WhatIfPartProps } from '../../../src/whatif/part'
import { WhyPart } from '../../../src/whatif/why/WhyPart'
import { READING } from '../answers'
import { stubIntersections } from '../intersection'
import { partProps } from '../timeAnswers'

export const PUT = 'pe:2000000'

export const WHY: WhyMoved = {
  from_paise: 6460,
  to_paise: 5975,
  index_paise: -900,
  index_beyond_delta_paise: 120,
  time_paise: -165,
  volatility_paise: 450,
  smile_paise: 105,
  futures_gap_paise: 25,
  left_over_paise: 0,
  by_the_minute: null,
}

type Answers = Partial<Record<WhatIfLineName, Partial<ReadingAnswer>>>

function askedIn(path: string) {
  const query = new URL(path, 'http://test').searchParams
  return { line: query.get('line') as WhatIfLineName, ts: Number(query.get('ts')), contract: query.get('contract') ?? '', version: Number(query.get('version')) }
}

export function openWhy(answers: Answers = {}, first: Partial<WhatIfPartProps> = {}, isSeen: (at: number) => boolean = () => true) {
  const asked: ReturnType<typeof askedIn>[] = []
  vi.stubGlobal(
    'fetch',
    vi.fn(async (path: string) => {
      const each = askedIn(path)
      asked.push(each)
      return Response.json({ ...READING, why: WHY, missing: {}, ...each, ...answers[each.line] })
    }),
  )
  const seen = stubIntersections()
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const page = (props: Partial<WhatIfPartProps>) => (
    <QueryClientProvider client={client}>
      <WhyPart {...partProps({ shown: ['spot', PUT], ...props })} />
    </QueryClientProvider>
  )
  const view = render(page(first))
  seen.show(isSeen)
  return {
    asked,
    seen,
    show: (props: Partial<WhatIfPartProps>) => {
      view.rerender(page(props))
      seen.show(isSeen)
    },
  }
}
