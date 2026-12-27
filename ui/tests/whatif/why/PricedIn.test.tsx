import { screen, waitFor, within } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { PICTURE, SETTING } from '../answers'
import { openWhy } from './whyPage'

const FAR = 'The two lie further apart than on 95 of 100 past days: then the options know of something history does not.'

function part() {
  return within(screen.getByRole('region', { name: 'Priced in against what came' }))
}

function expected(changed: Partial<typeof PICTURE.expected>) {
  return { picture: { ...PICTURE, expected: { ...PICTURE.expected, ...changed } } }
}

describe('priced in against what came', () => {
  it('says for each line and the real day how far it moved against what the options priced', async () => {
    openWhy({ lower: { priced_in: { priced_percent: 0.52, moved_percent: 0.73, times: 1.4 } }, real: { priced_in: null, missing: { priced_in: 'not_reached_yet' } } })
    const rows = () => part().getAllByRole('listitem').map((each) => each.textContent)
    await waitFor(() =>
      expect(rows()).toEqual([
        'Lower1.4 timesMoved 0.73%; the options priced 0.52%.',
        'Normal1.2 timesMoved 0.61%; the options priced 0.52%.',
        'Upper1.2 timesMoved 0.61%; the options priced 0.52%.',
        'Added1.2 timesMoved 0.61%; the options priced 0.52%.',
        'RealunknownNot known: the replay has not gone further yet.',
      ]),
    )
  })

  it('has no row for an added line that is not there', async () => {
    openWhy({}, { setting: { ...SETTING, line: null } })
    await screen.findByRole('region', { name: 'Priced in against what came' })
    expect(part().getAllByRole('listitem')).toHaveLength(4)
  })

  it('says what the options expect beside what the cloud holds, and offers no mean over the paths', async () => {
    openWhy()
    expect(await screen.findByText('From 15:00 the options price ±0.52% to the close. Half of the paths stay within ±0.27%.')).toBeVisible()
    expect(part().getByText('How many times what the options priced each line moved:')).toBeVisible()
    expect(part().queryByText(FAR)).not.toBeInTheDocument()
    expect(part().queryByText(/average|mean/i)).not.toBeInTheDocument()
  })

  it('warns when the two lie further apart than on 95 of 100 past days', async () => {
    openWhy({}, expected({ further_apart_than_95_of_100_days: true }))
    expect(await screen.findByText(FAR)).toBeVisible()
  })

  it.each<[Partial<typeof PICTURE.expected>, string]>([
    [{ options_percent: null }, 'What the options price from 15:00 to the close is unknown. Half of the paths stay within ±0.27%.'],
    [{ half_of_the_paths_percent: null }, 'From 15:00 the options price ±0.52% to the close. How far half of the paths stay is unknown.'],
    [{ further_apart_than_95_of_100_days: null }, 'Whether the two lie far apart for a past day is unknown.'],
    [
      { further_apart_than_95_of_100_days: null, missing: { further_apart_than_95_of_100_days: 'under_30_minutes_left' } },
      'Whether the two lie far apart for a past day is unknown: under 30 minutes are left, and nothing was measured for so short a time.',
    ],
    [
      { options_percent: null, half_of_the_paths_percent: null, missing: { options_percent: 'no_smile', half_of_the_paths_percent: 'no_smile' } },
      'What the options price from 15:00 to the close and how far half of the paths stay is unknown: no option around the index traded at this minute.',
    ],
  ])('says what is unknown: %o', async (changed, said) => {
    openWhy({}, expected(changed))
    expect(await screen.findByText(said)).toBeVisible()
    expect(part().queryByText(FAR)).not.toBeInTheDocument()
  })
})
