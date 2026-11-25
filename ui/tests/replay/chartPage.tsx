import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { expect } from 'vitest'
import { type Route, json } from '../pages/admin/serve'
import { ATM, HIGHER, stubFrames } from './fixtures'
import { chartOf } from './lightweightCharts'
import { PATH, dayOf, replayRoutes, rising, sender, seriesPath, watch, watchWithTheStraddle } from './page'

export const SPOT = 'NIFTY spot'
export const DRAWABLE: Record<string, Route> = {
  [`GET ${seriesPath('vix')}`]: json(dayOf(rising(400, 1_400))),
  [`GET ${seriesPath('atm_straddle')}`]: json({ ...dayOf(rising(400, 20_000)), strike: rising(400).map(() => ATM) }),
  [`GET ${seriesPath('straddle', ATM)}`]: json(dayOf(rising(400, 21_000))),
  [`GET ${seriesPath('straddle', HIGHER)}`]: json(dayOf(rising(400, 22_000))),
  [`GET ${seriesPath('ce', ATM)}`]: json(dayOf(rising(400, 10_000))),
  [`GET ${seriesPath('ce', HIGHER)}`]: json(dayOf(rising(400, 8_000))),
  [`GET ${seriesPath('pe', ATM)}`]: json(dayOf(rising(400, 11_000))),
}

export function pane(name: string) {
  return within(screen.getByRole('region', { name: `Chart ${name}` }))
}

export function lastClose(label: string) {
  const last = chartOf(label).data().at(-1)
  return last?.close ?? last?.value
}

export async function layout(name: string) {
  await userEvent.click(within(screen.getByRole('group', { name: 'Charts shown' })).getByRole('button', { name }))
}

export async function drawn(label: string) {
  await waitFor(() => expect(chartOf(label).data()).not.toEqual([]))
  return chartOf(label)
}

export async function watched(routes: Record<string, Route> = {}) {
  const frames = stubFrames()
  const { sent, stream, view } = await watch(PATH, replayRoutes({ ...DRAWABLE, ...routes }))
  return { sent, view, send: sender(stream, frames) }
}

export async function watchedWithTheStraddle(routes: Record<string, Route> = {}) {
  const frames = stubFrames()
  const { sent, stream } = await watchWithTheStraddle({ ...DRAWABLE, ...routes })
  return { sent, send: sender(stream, frames) }
}
