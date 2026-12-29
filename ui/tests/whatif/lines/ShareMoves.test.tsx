import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { beforeEach, describe, expect, it } from 'vitest'
import type { ShareAnswer, ShareHour, ShareMover, ShareRefusedReason } from '../../../src/api/types/whatifShare'
import { forgetKept, writeKept } from '../../../src/pages/shell/kept'
import { movedLines } from '../../../src/whatif/charts/moved'
import { OFFER, PICTURE } from '../answers'
import { held, json } from '../../pages/admin/serve'
import { MINUTE, THREE, linesTab } from './page'

const ENDS = THREE + 60 * MINUTE
const SHARES = { ...OFFER, shares: true }
const ASK = 'GET /api/v1/replays/r1/what-if/share'

const mover = (of: string, change: Partial<ShareMover> = {}): ShareMover => ({
  of,
  weight_percent: 13.1,
  usual_hour_percent: 0.42,
  furthest_percent: 1.68,
  prices_until: '2023-03-14',
  days_without_prices: 0,
  refused: null,
  ...change,
})
const MOVERS = [mover('HDFCBANK'), mover('RELIANCE', { weight_percent: null, usual_hour_percent: null, furthest_percent: null, refused: 'no_prices', prices_until: '2023-02-20', days_without_prices: 15 }), mover('banks', { weight_percent: 31, furthest_percent: 1.05 })]

const level = (from: number, to: number) => [from, to]

function hour(change: Partial<ShareHour> = {}): ShareHour {
  return {
    of: 'HDFCBANK',
    percent: -1,
    usual_hours: -2.4,
    alone_percent: -0.13,
    paths: 1874,
    of_paths: 2000,
    missing: null,
    levels: {
      minutes: [THREE, ENDS],
      p5: level(2_000_455, 1_994_000),
      p25: level(2_000_455, 1_996_000),
      p50: level(2_000_455, 1_997_500),
      p75: level(2_000_455, 1_999_000),
      p95: level(2_000_455, 2_001_000),
    },
    without: { p5: 1_995_210, p25: 1_998_330, p50: 2_000_470, p75: 2_002_610, p95: 2_005_740 },
    ...change,
  }
}

function answer(asked: ShareHour | null, version = 1, movers: readonly ShareMover[] = MOVERS): ShareAnswer {
  return { version, minute_ts: THREE, ends_ts: ENDS, movers, asked }
}

const movers = (version = 1) => `${ASK}?version=${version}`
const asks = (of: string, percent: number, version = 1) => `${ASK}?of=${of}&percent=${percent}&version=${version}`

function block() {
  return within(screen.getByRole('region', { name: 'If a share moves' }))
}

async function ask(percent: string, of?: string) {
  const field = await block().findByRole('spinbutton', { name: 'Percent within the hour' })
  if (of !== undefined) {
    await userEvent.selectOptions(block().getByRole('combobox', { name: 'What moves' }), of)
  }
  await userEvent.clear(field)
  await userEvent.type(field, percent)
  await userEvent.click(block().getByRole('button', { name: 'Show it' }))
}

describe('the question what NIFTY does if a share moves', () => {
  beforeEach(forgetKept)

  it('tells the answer in words, for a fall', async () => {
    linesTab({ offer: SHARES }, { [movers()]: json(answer(null)), [asks('HDFCBANK', -1)]: json(answer(hour())) })
    await ask('-1')
    expect(
      await block().findByText(
        'If HDFCBANK falls 1% by 16:00, NIFTY stands between 19,940 and 20,010 in 90 of 100 paths, with 19,975 in the middle. Without it, between 19,952 and 20,057. Its own weight alone moves NIFTY by 0.13%.',
      ),
    ).toBeVisible()
    expect(
      block().getByText('This tells what came along in past hours in which HDFCBANK fell like this. It does not foretell that HDFCBANK will fall. It rests on 1,874 of 2,000 paths.'),
    ).toBeVisible()
    expect(block().getByText('What options would cost then has not been tested, so it is not shown.')).toBeVisible()
  })

  it('tells a rise of the banks as of many', async () => {
    const rise = hour({ of: 'banks', percent: 0.8, alone_percent: 0.25 })
    linesTab({ offer: SHARES }, { [movers()]: json(answer(null)), [asks('banks', 0.8)]: json(answer(rise)) })
    await ask('0.8', 'banks')
    expect(await block().findByText(/^If the banks rise 0\.8% by 16:00, NIFTY stands .* Their own weight alone moves NIFTY by 0\.25%\.$/)).toBeVisible()
    expect(block().getByText(/^This tells what came along in past hours in which the banks rose like this\. It does not foretell that the banks will rise\./)).toBeVisible()
  })

  it('offers each share with its weight and no move further than the largest that was tested', async () => {
    const { sent } = linesTab({ offer: SHARES }, { [movers()]: json(answer(null)) })
    const names = await block().findAllByRole('option')
    expect(names.map((each) => each.textContent)).toEqual(['HDFCBANK, 13.1% of the index', 'RELIANCE', 'The banks, 31% of the index'])
    expect(block().getByRole('spinbutton')).toHaveAttribute('max', '1.68')
    await ask('1.7')
    expect(block().getByRole('alert')).toHaveTextContent('The largest move that was tested is 1.68%, up or down.')
    await ask('0')
    expect(block().getByRole('alert')).toHaveTextContent('Give a move in percent, below 0 for a fall.')
    expect(sent.filter(({ path }) => path.includes('of=') && path.includes('/share'))).toEqual([])
  })

  it('asks once for one press, and by itself again with the next picture', async () => {
    const next = held()
    const routes = { [movers()]: json(answer(null)), [movers(2)]: json(answer(null, 2)), [asks('HDFCBANK', -1)]: json(answer(hour())), [asks('HDFCBANK', -1, 2)]: next.route }
    const { sent, put } = linesTab({ offer: SHARES }, routes)
    await ask('-1')
    await block().findByText(/^If HDFCBANK falls 1%/)
    const asked = () => sent.filter(({ path }) => path.includes('of=HDFCBANK')).map(({ path }) => path.slice(-1))
    expect(asked()).toEqual(['1'])
    act(() => put({ picture: { ...PICTURE, version: 2 } }))
    await waitFor(() => expect(asked()).toEqual(['1', '2']))
    expect(block().queryByText(/^If HDFCBANK falls 1%/)).toBeNull()
    next.answer(answer(hour({ paths: 1200 }), 2))
    expect(await block().findByText(/It rests on 1,200 of 2,000 paths\.$/)).toBeVisible()
  })

  it('takes the answer off as soon as something else is to move, so that no refusal stands beside it', async () => {
    const shut = mover('HDFCBANK', { refused: 'not_tested', furthest_percent: null, usual_hour_percent: null })
    const both = [mover('banks', { weight_percent: 31 }), shut]
    linesTab({ offer: SHARES }, { [movers()]: json(answer(null, 1, both)), [asks('banks', -1)]: json(answer(hour({ of: 'banks' }), 1, both)) })
    await ask('-1', 'banks')
    await block().findByText(/^If the banks fall 1%/)
    await userEvent.selectOptions(block().getByRole('combobox', { name: 'What moves' }), 'HDFCBANK')
    expect(block().getByText(/has not passed its test/)).toBeVisible()
    expect(block().queryByText(/^If the banks fall 1%/)).toBeNull()
    expect(block().queryByRole('button', { name: 'Take it off' })).toBeNull()
  })

  it('comes back to the tab with what was asked, and says once why it is shut by now', async () => {
    const shut = [mover('HDFCBANK'), mover('banks', { weight_percent: 31, refused: 'not_tested', furthest_percent: null })]
    const none = hour({ of: 'banks', percent: 0.5, levels: null, without: null, paths: null, missing: 'not_tested' })
    writeKept('whatif:r1:share', { of: 'banks', percent: 0.5 })
    linesTab({ offer: SHARES }, { [movers()]: json(answer(null, 1, shut)), [asks('banks', 0.5)]: json(answer(none, 1, shut)) })
    expect(await block().findByRole('combobox', { name: 'What moves' })).toHaveValue('banks')
    await block().findByRole('button', { name: 'Take it off' })
    await waitFor(() => expect(block().getAllByText(/has not passed its test/)).toHaveLength(1))
  })

  it('is taken off again', async () => {
    linesTab({ offer: SHARES }, { [movers()]: json(answer(null)), [asks('HDFCBANK', -1)]: json(answer(hour())) })
    await ask('-1')
    await block().findByText(/^If HDFCBANK falls 1%/)
    await userEvent.click(block().getByRole('button', { name: 'Take it off' }))
    expect(block().queryByText(/^If HDFCBANK falls 1%/)).toBeNull()
    expect(block().queryByRole('button', { name: 'Take it off' })).toBeNull()
  })

  it('is not on the page where no share is installed', () => {
    const { sent } = linesTab()
    expect(screen.queryByRole('region', { name: 'If a share moves' })).toBeNull()
    expect(sent.some(({ path }) => path.includes('/share'))).toBe(false)
  })

  it.each<[ShareRefusedReason, RegExp]>([
    ['not_tested', /has not passed its test/],
    ['too_late', /^After 14:15/],
    ['no_weight', /younger than 240 days/],
    ['no_prices', /are not all there/],
    ['too_few_hours', /^Too few past hours/],
    ['no_vix', /^India VIX is not known/],
    ['beyond_tested', /further than any move/],
  ])('says why nothing can be asked where the reason is %s', async (refused, words) => {
    const one = mover('HDFCBANK', { refused, furthest_percent: null, usual_hour_percent: null })
    linesTab({ offer: SHARES }, { [movers()]: json(answer(null, 1, [one])) })
    expect(await block().findByText(words)).toBeVisible()
    expect(block().queryByRole('button', { name: 'Show it' })).toBeNull()
    expect(block().queryByRole('spinbutton')).toBeNull()
  })

  it('says until when a share holds prices, and why an answer is missing', async () => {
    const late = mover('HDFCBANK', { prices_until: '2023-02-20', days_without_prices: 15 })
    const none = hour({ levels: null, without: null, paths: null, usual_hours: null, alone_percent: null, missing: 'too_few_hours' })
    linesTab({ offer: SHARES }, { [movers()]: json(answer(null, 1, [late])), [asks('HDFCBANK', -1)]: json(answer(none, 1, [late])) })
    expect(await block().findByText('Its prices end on 20 February 2023: 15 trading days since are missing.')).toBeVisible()
    await ask('-1')
    expect(await block().findByText(/^Too few past hours/)).toBeVisible()
  })
})

describe('the lines of a move on the chart of the spot', () => {
  it('are the middle and 90 of 100 on either side, over the hour alone', () => {
    const lines = movedLines(answer(hour()))
    expect(lines.map(({ words, isMiddle, levels }) => [words, isMiddle, levels])).toEqual([
      ['With the move, low', false, [20_004.55, 19_940]],
      ['With the move, middle', true, [20_004.55, 19_975]],
      ['With the move, high', false, [20_004.55, 20_010]],
    ])
    expect(lines[0].minutes).toEqual([THREE, ENDS])
    expect(movedLines(answer(null))).toEqual([])
    expect(movedLines(undefined)).toEqual([])
  })
})
