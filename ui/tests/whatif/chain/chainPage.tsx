import { QueryClient, QueryClientProvider } from '@tanstack/react-query'
import { act, render } from '@testing-library/react'
import { vi } from 'vitest'
import type { ChainAnswer, ChainPrice, WhatIfLineName } from '../../../src/api/types/whatif'
import { ChainPart } from '../../../src/whatif/chain/ChainPart'
import type { WhatIfPartProps } from '../../../src/whatif/part'
import { type Later, type Route, json, serve } from '../../pages/admin/serve'
import { CHAIN, PICTURE } from '../answers'
import { stubIntersections } from '../intersection'
import { REPLAY, partProps } from '../timeAnswers'

const NO_SPREAD = { spread_paise: null, spread_days: null }

type Sized = (entries: { contentRect: { width: number } }[]) => void

export function chainPath(line: WhatIfLineName, ts: number, version = PICTURE.version, spread = 0) {
  return `/api/v1/replays/${REPLAY}/what-if/chain?line=${line}&ts=${ts}&spread=${spread}&version=${version}`
}

export function chainAt(line: WhatIfLineName, ts: number, changed: Partial<ChainAnswer> = {}): Route {
  return json({ ...CHAIN, strikes: CHAIN.strikes.map((row) => ({ ...row, ce: { ...row.ce, ...NO_SPREAD }, pe: { ...row.pe, ...NO_SPREAD } })), line, ts, ...changed })
}

export function priced(price: number | null, changed: Partial<ChainPrice> = {}): ChainPrice {
  return { price_paise: price, ...NO_SPREAD, at_the_start_paise: 5000, iv: 0.13, beyond_traded_strikes: false, missing: {}, ...changed }
}

export function stubWidth() {
  const told = new Set<Sized>()
  vi.stubGlobal(
    'ResizeObserver',
    class {
      private readonly tell: Sized
      constructor(tell: Sized) {
        this.tell = tell
      }
      observe() {
        told.add(this.tell)
      }
      disconnect() {
        told.delete(this.tell)
      }
    },
  )
  return (rem: number) => act(() => told.forEach((tell) => tell([{ contentRect: { width: rem * 16 } }])))
}

export function openChain(routes: Record<string, Route | Later>, first: Partial<WhatIfPartProps> = {}, isSeen = true) {
  document.documentElement.style.fontSize = '16px'
  const sent = serve(routes)
  const seen = stubIntersections()
  const wide = stubWidth()
  const client = new QueryClient({ defaultOptions: { queries: { retry: false } } })
  const page = (props: Partial<WhatIfPartProps>) => (
    <QueryClientProvider client={client}>
      <ChainPart {...partProps(props)} />
    </QueryClientProvider>
  )
  const view = render(page(first))
  seen.show(() => isSeen)
  return { sent, seen, wide, show: (props: Partial<WhatIfPartProps>) => view.rerender(page(props)) }
}
