import { screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { Content } from '../../../src/whatif/contents'
import { drawings, drawnNames, keep, pictureOf, settle, startAndDraw, stateAt, versionsShown } from './desk'

vi.mock('../../../src/whatif/WhatIfChart', () => import('../../whatif/StandInChart'))
vi.mock('../../../src/pages/whatif/parts', () => ({ PARTS: [] }))

const PUTS: Content[] = [-5, -4, -3, -2, -1, 0, 1, 2, 3].map((steps) => ({ kind: 'pe', steps }))
const MANY: Content[] = [{ kind: 'spot' }, { kind: 'atm_straddle' }, ...PUTS]

beforeEach(() => localStorage.clear())

function status() {
  return screen.getByRole('group', { name: 'Where it stands' })
}

function held() {
  const waiting: ((answer: Response) => void)[] = []
  return {
    reply: () => new Promise<Response>((resolve) => waiting.push(resolve)),
    async answer(...pictures: unknown[]) {
      const due = waiting.splice(0, pictures.length)
      due.forEach((resolve, at) => resolve(Response.json(pictures[at])))
      await settle()
    },
    out: () => waiting.length,
  }
}

describe('the pictures the page asks for', () => {
  it('come in two requests when a view holds more than eight, the big charts in the first', async () => {
    keep(MANY)
    const { pictures, screens } = await startAndDraw()
    pictures.asked = []
    screens.show(() => true)
    await settle()
    expect(pictures.asked.map((keys) => keys.length)).toEqual([8, 3])
    expect(pictures.asked[0].slice(0, 2)).toEqual(['spot', 'atm_straddle'])
    expect(new Set(pictures.asked.flat()).size).toBe(11)
    expect(versionsShown()).toEqual(['1'])
  })

  it('never stand in two versions beside each other: the one before stays until both agree', async () => {
    keep(MANY)
    const { pictures, screens, say } = await startAndDraw()
    screens.show(() => true)
    await settle()
    const server = held()
    pictures.reply = server.reply
    pictures.asked = []
    await say(stateAt(1, { version: 2 }))
    const [first, second] = pictures.asked
    await server.answer(pictureOf(first, 2, 1), pictureOf(second, 3, 2))
    expect(versionsShown()).toEqual(['1'])
    await say(stateAt(2, { version: 3 }))
    expect(pictures.asked.slice(2)).toEqual([first, second])
    await server.answer(pictureOf(first, 3, 2), pictureOf(second, 3, 2))
    expect(versionsShown()).toEqual(['3'])
  })

  it('are asked for once a version, and the newest alone after a slow answer', async () => {
    const { pictures, say } = await startAndDraw()
    const server = held()
    pictures.reply = server.reply
    pictures.asked = []
    for (const version of [2, 3, 4, 5]) {
      await say(stateAt(version, { version }))
    }
    expect(pictures.asked).toHaveLength(1)
    await server.answer(pictureOf(['spot', 'atm_straddle'], 2, 2))
    expect(versionsShown()).toEqual(['2'])
    expect(pictures.asked).toHaveLength(2)
    await server.answer(pictureOf(['spot', 'atm_straddle'], 5, 5))
    expect(versionsShown()).toEqual(['5'])
    expect(server.out()).toBe(0)
    expect(pictures.asked).toHaveLength(2)
  })

  it('say nothing of the place among the paths at their own minute, where every path stands on the real price', async () => {
    const { say } = await startAndDraw()
    await say(stateAt(0, { near: { ts: stateAt(0).ts, below: 0, path: 0 } }))
    expect(status()).toHaveTextContent('The picture stands on 09:45')
    expect(status()).not.toHaveTextContent(/The real price is/)
  })

  it('are left alone while only the second and the place among the paths move on', async () => {
    const { pictures, say } = await startAndDraw()
    pictures.asked = []
    expect(status()).not.toHaveTextContent(/The real price is/)
    await say(stateAt(0.25, { minute_ts: stateAt(0).ts, near: { ts: stateAt(0.25).ts, below: 912, path: 7 } }))
    expect(status()).toHaveTextContent('The real price is near the 912th path of 2,000')
    await say(stateAt(0.5, { minute_ts: stateAt(0).ts, near: { ts: stateAt(0.5).ts, below: 80, path: 1204 } }))
    expect(status()).toHaveTextContent('09:45:30')
    expect(status()).toHaveTextContent('The real price is near the 80th path of 2,000')
    expect(status()).toHaveTextContent('The picture stands on 09:45')
    expect(pictures.asked).toEqual([])
  })
})

describe('a minute without a picture', () => {
  it('has the reason in its place, and the charts go on without one', async () => {
    const { pictures, say } = await startAndDraw()
    pictures.asked = []
    const { ts } = stateAt(3)
    await say(stateAt(3, { version: 2, refused: { reason: 'no_smile', ts } }))
    expect(status()).toHaveTextContent('No option around the index traded at 09:48, so nothing is drawn.')
    expect(versionsShown()).toEqual(['none'])
    expect(drawings()).toHaveLength(2)
    await say(stateAt(4, { version: 2, refused: { reason: 'no_index', ts } }))
    expect(status()).toHaveTextContent('The index is unknown at 09:48, so nothing is drawn.')
    expect(pictures.asked).toEqual([])
  })

  it('after a step back shows nothing of later, not even while the new one is on its way', async () => {
    const { pictures, say } = await startAndDraw()
    pictures.reply = (keys) => Response.json(pictureOf(keys, 5, 20))
    await say(stateAt(20, { version: 5 }))
    expect(versionsShown()).toEqual(['5'])
    pictures.asked = []
    await say(stateAt(4, { version: 6, minute_ts: null, near: null }))
    expect(versionsShown()).toEqual(['none'])
    expect(pictures.asked).toEqual([])
    expect(status()).toHaveTextContent('The picture is being drawn…')
    const server = held()
    pictures.reply = server.reply
    await say(stateAt(4, { version: 6 }))
    expect(versionsShown()).toEqual(['none'])
    await server.answer(pictureOf(['spot', 'atm_straddle'], 6, 4))
    expect(versionsShown()).toEqual(['6'])
  })

  it('says who comes first, and how many minutes were left out', async () => {
    const { say } = await startAndDraw()
    await say(stateAt(1, { waiting: true, left_out: 12, minute_ts: stateAt(0).ts }))
    expect(status()).toHaveTextContent('The picture stands on 09:45, 12 minutes left out at this speed. Another picture is being drawn first. Yours comes next.')
  })
})

describe('a read that fails', () => {
  it('leaves the last picture with its minute, and reads again on a press', async () => {
    const { pictures, say } = await startAndDraw()
    pictures.reply = () => Response.json({ error: { code: 'internal', message: 'the store could not be read' } }, { status: 500 })
    await say(stateAt(1, { version: 2 }))
    expect(await screen.findByText(/the store could not be read/)).toBeInTheDocument()
    expect(versionsShown()).toEqual(['1'])
    expect(status()).toHaveTextContent('The picture stands on 09:45')
    pictures.reply = (keys) => Response.json(pictureOf(keys, 2, 1))
    await userEvent.click(screen.getByRole('button', { name: 'Try again' }))
    await settle()
    expect(versionsShown()).toEqual(['2'])
    expect(drawnNames()).toEqual(['NIFTY spot', 'NIFTY ATM straddle'])
    expect(screen.queryByText(/the store could not be read/)).not.toBeInTheDocument()
  })

  it('says what the replay says when it was closed elsewhere', async () => {
    const { send } = await startAndDraw()
    send(['error', { error: { code: 'replay_closed', message: 'this replay was closed because another was opened' } }])
    expect(await screen.findByText('this replay was closed because another was opened')).toBeInTheDocument()
  })
})
