import '@testing-library/jest-dom/vitest'
import { cleanup, configure } from '@testing-library/react'
import { afterEach, beforeEach, vi } from 'vitest'
import { forgetKept } from '../src/pages/shell/kept'
import { FakeEventSource } from './support/fakeEventSource'

const drawnNowhere = vi.hoisted(() => ({ default: { react: () => Promise.resolve(), purge: () => undefined } }))
vi.mock('plotly.js-dist-min', () => drawnNowhere)
vi.mock('plotly.js-cartesian-dist-min', () => drawnNowhere)
vi.mock('plotly.js-finance-dist-min', () => drawnNowhere)
vi.mock('plotly.js-gl2d-dist-min', () => drawnNowhere)

configure({ asyncUtilTimeout: 5_000 })

beforeEach(() => {
  FakeEventSource.opened = []
  vi.stubGlobal('EventSource', FakeEventSource)
})

afterEach(() => {
  cleanup()
  forgetKept()
  vi.unstubAllGlobals()
})

window.scrollTo = () => {}
Object.defineProperty(HTMLElement.prototype, 'clientHeight', { configurable: true, get: () => 600 })
Object.defineProperty(HTMLElement.prototype, 'clientWidth', { configurable: true, get: () => 800 })
