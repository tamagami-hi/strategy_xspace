import { screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it, vi } from 'vitest'
import type { PictureAnswer } from '../../../src/api/types/whatif'
import { type Later, type Route, held, json } from '../admin/serve'
import { START, pictureOf, settle, startAndDraw, stateAt } from './desk'

vi.mock('../../../src/whatif/WhatIfChart', () => import('../../whatif/StandInChart'))
vi.mock('../../../src/pages/whatif/parts', () => ({ PARTS: [] }))

const MINUTE = 60_000
const KEPT = 'PUT /api/v1/replays/r1/what-if/kept'

beforeEach(() => localStorage.clear())

function rankedFrom(since: number, version: number, minutes: number) {
  return (keys: string[]): Response => {
    const picture: PictureAnswer = {
      ...pictureOf(keys, version, minutes),
      ranked: { form: 'average_gap', since_ts: START + since * MINUTE, scored_ts: START + minutes * MINUTE, passed: null, within_paise: null, close_paths: null, missing: { closest: 'too_early' }, closest: [] },
    }
    return Response.json(picture)
  }
}

function status() {
  return screen.getByRole('group', { name: 'Where it stands' })
}

function button() {
  return screen.getByRole('button', { name: 'Keep this picture' })
}

async function atTheTwentieth(kept: Route | Later) {
  const started = await startAndDraw({ [KEPT]: kept })
  started.pictures.reply = rankedFrom(0, 5, 20)
  await started.say(stateAt(20, { version: 5 }))
  started.pictures.asked = []
  const puts = () => started.sent.filter(({ path }) => path.endsWith('/kept')).map(({ body }) => body)
  return { ...started, puts }
}

describe('keeping the picture on the screen', () => {
  it('sends its version, reads the picture again and says since when the paths are ranked', async () => {
    const { pictures, puts } = await atTheTwentieth(json({ version: 5, since_ts: START + 20 * MINUTE }))
    expect(status()).toHaveTextContent('Paths ranked since 09:45')
    pictures.reply = rankedFrom(20, 5, 20)
    await userEvent.click(button())
    await settle()
    expect(puts()).toEqual([{ version: 5 }])
    expect(pictures.asked).toEqual([['spot', 'atm_straddle']])
    expect(status()).toHaveTextContent('Paths ranked since 10:05')
  })

  it('sends nothing for the picture that is kept already, nor twice for one press', async () => {
    const answer = held()
    const { pictures, puts } = await atTheTwentieth(answer.route)
    await userEvent.click(button())
    expect(button()).toHaveAttribute('aria-disabled', 'true')
    await userEvent.click(button())
    expect(puts()).toHaveLength(1)
    pictures.reply = rankedFrom(20, 5, 20)
    answer.answer({ version: 5, since_ts: START + 20 * MINUTE })
    await settle()
    expect(button()).toHaveAttribute('title', 'The paths of this picture are the ones that are ranked.')
    await userEvent.click(button())
    expect(puts()).toHaveLength(1)
  })

  it.each([
    ['what_if_moved', 409, 'The picture of 10:05 is gone, because a newer one has been drawn. Press again to keep that one.'],
    ['not_found', 404, 'The picture of 10:05 was not kept: the replay has no what-if.'],
  ])('says why it was refused (%s), and the paths stay ranked as they were', async (code, http, words) => {
    const { pictures } = await atTheTwentieth(json({ error: { code, message: 'the replay has no what-if' } }, http))
    await userEvent.click(button())
    expect(await screen.findByText(words)).toBeVisible()
    expect(status()).toHaveTextContent('Paths ranked since 09:45')
    expect(pictures.asked).toEqual([])
    await userEvent.click(screen.getByRole('button', { name: 'Hide why it was not kept' }))
    expect(screen.queryByText(words)).not.toBeInTheDocument()
  })

  it("follows the next picture's own minute after a step back before the kept one, and keeps nothing by itself", async () => {
    const { pictures, puts, say } = await atTheTwentieth(json({ version: 5, since_ts: START + 20 * MINUTE }))
    expect(button()).toHaveAttribute('title', 'Rank the paths of 10:05 from now on. Going back before 10:05 gives this up.')
    pictures.reply = rankedFrom(20, 5, 20)
    await userEvent.click(button())
    await settle()
    pictures.reply = rankedFrom(8, 6, 8)
    await say(stateAt(8, { version: 6 }))
    expect(status()).toHaveTextContent('Paths ranked since 09:53')
    expect(puts()).toHaveLength(1)
  })

  it('is not offered before there is a picture, nor where no path is ranked', async () => {
    const { say } = await startAndDraw()
    expect(screen.queryByRole('button', { name: 'Keep this picture' })).not.toBeInTheDocument()
    await say(stateAt(1, { version: 2, minute_ts: null }))
    expect(screen.queryByRole('button', { name: 'Keep this picture' })).not.toBeInTheDocument()
    expect(status()).not.toHaveTextContent('ranked')
  })
})
