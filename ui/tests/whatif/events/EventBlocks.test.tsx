import { render, screen, within } from '@testing-library/react'
import type { ReactNode } from 'react'
import { describe, expect, it, vi } from 'vitest'
import type { PictureAnswer } from '../../../src/api/types/whatif'
import type { Explained } from '../../../src/api/types/whatifEvents'
import { BasisPart } from '../../../src/whatif/basis/BasisPart'
import { SETTING } from '../answers'
import { PROVEN, partProps } from '../timeAnswers'
import { ALL, BUDGET, CLOSES, ELECTION, ELEVEN, FEW, GAP, HALT, HELD, LAST_HALF_HOUR, LAST_HOUR, MONTHLY, RBI, RBI_OVER, RBI_WITHOUT_A_MINUTE, TEN, at, pictureAt, stretch } from './cases'

vi.mock('@tanstack/react-router', async (original) => ({
  ...(await original<object>()),
  Link: ({ to, search, children, ...rest }: { to: string; search: Record<string, string | undefined>; children: ReactNode }) => (
    <a {...rest} href={`${to}?${new URLSearchParams(Object.entries(search).flatMap(([key, value]) => (value === undefined ? [] : [[key, String(value)]])))}`}>
      {children}
    </a>
  ),
}))

const ON_CANDLES = { ...partProps().session, source: 'candles' as const }
const NOTHING = 'Nothing special is entered or seen for this day.'

function shown(explained: readonly Explained[] | null | undefined, minute = at(9, 45), changed: Partial<PictureAnswer> = {}, read = at(9, 45)) {
  const picture = pictureAt(minute, explained, { halted: { paths: 3, from_ts: at(13) }, ...changed })
  return render(<BasisPart {...partProps({ session: ON_CANDLES, offer: HELD, picture, setting: { ...SETTING, minute_ts: read, vix_x100: 2840 } })} />)
}

function block(name: string) {
  return screen.getByRole('region', { name })
}

function sentences(name: string) {
  return within(block(name)).getAllByText((_, element) => element?.tagName === 'P').map((each) => each.textContent)
}

function few(each: Explained, days: number): Explained {
  const stretches = each.stretches.map((of) => ({ ...of, days, further: Math.min(1, days), middle_times: null }))
  return { ...each, earlier: { days, not_read: 0, without_a_minute: 0 }, stretches, missing: { middle_times: 'fewer_than_three_days' } }
}

describe('what stands behind a warning', () => {
  it('stands at the head of the tab, a block for each kind, in the order of the plan', () => {
    shown([HALT, FEW, LAST_HOUR, MONTHLY, GAP, ELECTION, RBI, BUDGET])
    const names = screen.getAllByRole('region').map((each) => each.getAttribute('aria-label'))
    expect(names).toEqual([
      'Budget day', 'RBI day', 'Election day', 'Large gap', 'Monthly expiry', 'The last hour of an expiry day', 'Few days', 'Trading halts',
      'The past days', 'What has been tested',
    ])
  })

  it('says on an ordinary day that nothing special is known', () => {
    shown([])
    expect(screen.getByText(NOTHING)).toBeVisible()
    expect(block('Trading halts')).toHaveTextContent('3 of 2,000 paths reach a trading halt, the first at 13:00. Nothing is drawn after it.')
  })

  it.each([undefined, null])('does not call a day ordinary for which the answer says nothing: %s', (explained) => {
    shown(explained)
    expect(screen.queryByText(NOTHING)).not.toBeInTheDocument()
    expect(screen.getByText('Whether this is a special day is unknown: the answer gives no reason.')).toBeVisible()
  })

  it('waits for the first picture', () => {
    render(<BasisPart {...partProps({ picture: null })} />)
    expect(screen.queryByText(NOTHING)).not.toBeInTheDocument()
    expect(screen.getByText('Whether this is a special day is told with the first picture.')).toBeVisible()
  })

  it('says of an RBI day what and when, how many earlier days, how far the index went and what the paths do not know', () => {
    shown([RBI])
    expect(sentences('RBI day')).toEqual([
      'The RBI announces its decision at 10:00.',
      '9 earlier RBI days are held; 2 more are entered and not read here, kept unseen or not held. On 1 of them the minute is not entered, so it is in no figure.',
      'Within 15 minutes the index went 1.3 times as far as on the middle path, the middle one of 8 days; at the furthest 2.5 times. On 6 of the 8 it went further than the middle path; about half would be right.',
      'Within 60 minutes the index went 1.2 times as far as on the middle path, the middle one of 8 days; at the furthest 2.1 times. On 5 of the 8 it went further than the middle path; about half would be right.',
      'The paths do not know that anything is announced at 10:00: that minute is like any other to them. Of the 640 past days they are drawn from 5 were RBI days.',
      'The times hold a day beside the middle path, each by its own India VIX and by what is usual at that hour.',
      '4 of the 9 days: the newest, and the one that went furthest.',
    ])
  })

  it('says of a Budget day all of it to the close', () => {
    shown([BUDGET])
    const [what, earlier, , , close, unknowing] = sentences('Budget day')
    expect(what).toBe('The Budget speech begins at 11:00.')
    expect(earlier).toBe('5 earlier Budget days are held.')
    expect(close).toMatch(/^From 11:00 to the close the index went 2\.1 times as far as on the middle path, the middle one of 5 days; at the furthest 3\.9 times\./)
    expect(unknowing).toBe('The paths do not know that a Budget is read. Of the 640 past days they are drawn from 5 were Budget days. Their volatility follows the index as on any day.')
  })

  it.each([
    [ELECTION, 'Election day', 'The votes of a general election are counted today, from 08:00, before the market opens.', 'The paths do not know that votes are counted. Of the 640 past days they are drawn from 1 was an election day.'],
    [GAP, 'Large gap', 'NIFTY opened 1.3% below the evening before, 1.9 times a usual night.', "The paths begin after the gap and do not know of it: a day's movement is counted from 09:16."],
    [MONTHLY, 'Monthly expiry', 'Monthly expiry: the settlement is made in the last half hour, from 15:00.', 'Up to 15:00 the paths make no difference between a monthly and a weekly expiry. The last half hour they draw by how far it went on earlier monthly expiry days.'],
    [LAST_HOUR, 'The last hour of an expiry day', 'The last hour of a weekly expiry day.', "The prices of this hour were judged by no mark. The figures here are the index's alone."],
    [LAST_HALF_HOUR, 'The last half hour of an expiry day', 'The last half hour of a monthly expiry day.', "The prices of this hour were judged by no mark. The figures here are the index's alone."],
    [FEW, 'Few days', 'India VIX stands at 28.40. Only 93 past days with as much time left had one near it.', 'The paths are drawn from these days, so each of them weighs much, and how far they went says nothing more.'],
    [HALT, 'Trading halts', '3 of 2,000 paths reach a trading halt, the first at 13:00.', 'What the market does after a halt is not drawn.'],
  ])('says what it is and what the paths do not know: %#', (explained, name, what, unknowing) => {
    shown([explained])
    expect(sentences(name)[0]).toBe(what)
    expect(sentences(name)).toContain(unknowing)
    expect(screen.queryByText(NOTHING)).not.toBeInTheDocument()
  })

  it('counts one day, and none, in the right words', () => {
    shown([{ ...RBI, earlier: { days: 1, not_read: 1, without_a_minute: 1 }, drawn_from: { days: 640, such: 0 } }])
    expect(sentences('RBI day')[1]).toBe('1 earlier RBI day is held; 1 more is entered and not read here, kept unseen or not held. On 1 of them the minute is not entered, so it is in no figure.')
    expect(block('RBI day')).toHaveTextContent('Of the 640 past days they are drawn from none was an RBI day.')
  })

  it('says a gap up as a gap up', () => {
    shown([{ ...GAP, gap: { percent: 0.85, times_usual: 1.6 } }])
    expect(sentences('Large gap')[0]).toBe('NIFTY opened 0.85% above the evening before, 1.6 times a usual night.')
  })

  it('tells at which minute India VIX was read once the picture has moved on', () => {
    shown([FEW], at(10, 5))
    expect(sentences('Few days')[0]).toBe('At 09:45 India VIX stood at 28.40. Only 93 past days with as much time left had one near it.')
  })

  it.each([
    [at(9, 29), 'India VIX closed at 28.40 the evening before.'],
    [at(9, 30), 'India VIX stands at 28.40.'],
  ])('names the evening’s India VIX for a start before 09:30, which the engine counts by: %i', (read, words) => {
    shown([FEW], read, {}, read)
    expect(sentences('Few days')[0]).toBe(`${words} Only 93 past days with as much time left had one near it.`)
  })

  it('counts the stretch that is left from the minute of the picture on', () => {
    shown([{ ...RBI, stretches: [stretch('hour', at(10, 20), ELEVEN)] }], at(10, 20))
    const [what, , left] = sentences('RBI day')
    expect(what).toBe('The RBI announced its decision at 10:00.')
    expect(left).toMatch(/^Within the next 40 minutes the index went 1\.2 times/)
  })

  it('says that the hour is over, with no figure of it', () => {
    shown([RBI_OVER], at(11, 5))
    expect(sentences('RBI day')[0]).toBe('It came at 10:00; its hour is over.')
    expect(block('RBI day')).not.toHaveTextContent(/times as far/)
  })

  it('counts nothing where the minute is not entered', () => {
    shown([RBI_WITHOUT_A_MINUTE])
    expect(sentences('RBI day').slice(0, 2)).toEqual(['The RBI announces its decision today.', 'When it comes is not entered, so nothing is counted from its minute.'])
    expect(block('RBI day')).not.toHaveTextContent(/times as far/)
    expect(block('RBI day')).toHaveTextContent('The paths do not know that anything is announced today.')
  })

  it.each([1, 2])('shows no middle one of %i, and points at the days', (days) => {
    shown([few(ELECTION, days)])
    expect(sentences('Election day')).toContain('Too few for a middle one: the days stand below.')
    expect(block('Election day')).not.toHaveTextContent(/times as far|middle one of/)
    expect(within(block('Election day')).getByRole('table')).toBeVisible()
  })

  it('names the stretch that has too few days beside one that has enough', () => {
    const [quarter, hour] = RBI.stretches
    shown([{ ...RBI, stretches: [quarter, { ...hour, days: 2, middle_times: null }] }])
    expect(sentences('RBI day')).toContain('Within 60 minutes: too few for a middle one, the days stand below.')
    expect(block('RBI day')).toHaveTextContent('Within 15 minutes the index went 1.3 times')
  })

  it('shows no figure where no earlier day is held, or none can be counted', () => {
    const view = shown([{ ...few(RBI, 0), earlier: { days: 0, not_read: 2, without_a_minute: 0 }, days: [], missing: { days: 'no_earlier_day' } }])
    expect(sentences('RBI day')[1]).toBe('No earlier day of this kind is held, so there is no figure. 2 are entered and not read here, kept unseen or not held.')
    expect(block('RBI day')).not.toHaveTextContent(/times as far|too few/i)
    expect(within(block('RBI day')).queryByRole('table')).not.toBeInTheDocument()
    view.unmount()
    shown([{ ...few(RBI, 0), earlier: { days: 3, not_read: 0, without_a_minute: 0 }, missing: {} }])
    expect(sentences('RBI day')).toContain('Within 60 minutes: on none of the earlier days can it be counted.')
  })
})

describe('the earlier days of a block', () => {
  function rowOf(name: string) {
    const row = within(block(name)).getAllByRole('row')[1]
    return [within(row).getByRole('rowheader').textContent, ...within(row).getAllByRole('cell').map((each) => each.textContent)]
  }

  it('stand with how far the index went in each stretch, unknown and not counted apart', () => {
    shown([RBI])
    const heads = within(block('RBI day')).getAllByRole('columnheader').map((each) => each.textContent)
    expect(heads).toEqual(['Day', '15 min', '60 min'])
    const table = within(block('RBI day')).getByRole('table')
    const cells = within(table).getAllByRole('cell').map((each) => each.textContent)
    expect(cells.slice(0, 2)).toEqual(['0.5%1.3 times', '0.62%0.9 times'])
    expect(cells.slice(-2)).toEqual(['not counted', '0.4%unknown'])
  })

  it('open What if on that day at the same minute where the offer allows it, by its own kind of data', () => {
    shown([RBI], at(10, 20))
    const links = within(block('RBI day')).getAllByRole('link')
    expect(links.map((each) => [each.textContent, each.getAttribute('href')])).toEqual([
      ['8 Feb 2023', '/what-if?underlying=NIFTY&date=2023-02-08&minute=10%3A20'],
      ['7 Dec 2022', '/what-if?underlying=NIFTY&date=2022-12-07&minute=10%3A20&source=seconds'],
    ])
  })

  it('stand without a link and say why where it does not', () => {
    shown([RBI])
    const table = within(block('RBI day')).getByRole('table')
    expect(within(table).getByRole('rowheader', { name: /30 Sept 2022/ })).toHaveTextContent('kept unseen until the tool has been tested on it')
    expect(within(table).getByRole('rowheader', { name: /5 Aug 2022/ })).toHaveTextContent('What if holds no data of that day')
  })

  it('carry their own gap, or their own way from the evening before', () => {
    const view = shown([GAP])
    expect(rowOf('Large gap')).toEqual(['1 Feb 2023', '−1.45%', '0.9%1.1 times'])
    view.unmount()
    shown([{ ...HALT, earlier: { days: 1, not_read: 0, without_a_minute: 0 }, days: [{ ...GAP.days[0], percent: 10.4, went: [] }], missing: {} }])
    expect(rowOf('Trading halts')).toEqual(['1 Feb 2023', '10.4%'])
  })

  it('are the nearest first where the paths are drawn from them, without a figure', () => {
    shown([FEW])
    expect(within(block('Few days')).getAllByRole('listitem').map((each) => each.textContent?.slice(0, 11))).toEqual(['8 Feb 2023', '30 Sept 202'])
    expect(sentences('Few days')).toContain('2 of the 93 days, the nearest in India VIX first.')
  })

  it('say which are shown only where some are not', () => {
    shown([ELECTION])
    expect(within(block('Election day')).getAllByRole('row')).toHaveLength(2)
    expect(block('Election day')).not.toHaveTextContent(/of the 1 day|the newest/)
  })
})

describe('the words of every kind', () => {
  it('foretell nothing, name no direction, and put no percentage beside a count of paths', () => {
    const { container } = render(<BasisPart {...partProps({ offer: { ...PROVEN, ...HELD, marks: PROVEN.marks }, picture: pictureAt(at(9, 45), [...ALL, LAST_HALF_HOUR]) })} />)
    const text = container.textContent ?? ''
    expect(text).toContain('Of the 640 past days')
    expect(text).not.toMatch(/likel|chance|probab|will /i)
    expect(text).not.toMatch(/%[^.]{0,24}\bpaths\b|\bpaths\b[^.]{0,24}%/)
  })

  it('show of an RBI day neither its close nor India VIX', () => {
    shown([{ ...RBI, stretches: [...RBI.stretches, stretch('close', TEN, CLOSES)] }])
    expect(block('RBI day')).not.toHaveTextContent(/to the close/i)
    expect(sentences('RBI day').slice(0, 4).join(' ')).not.toContain('India VIX')
  })
})
