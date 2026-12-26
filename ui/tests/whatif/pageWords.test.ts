import { describe, expect, it } from 'vitest'
import { nearWords, refusedWords } from '../../src/whatif/words'

describe('the words of the page', () => {
  it.each([
    [80, 'near the 80th path of 2,000'],
    [1, 'near the 1st path of 2,000'],
    [2, 'near the 2nd path of 2,000'],
    [3, 'near the 3rd path of 2,000'],
    [11, 'near the 11th path of 2,000'],
    [112, 'near the 112th path of 2,000'],
    [1021, 'near the 1,021st path of 2,000'],
    [0, 'below all 2,000 paths'],
    [2000, 'above all 2,000 paths'],
  ])('tell the place with %i paths below the price, never a chance', (below, words) => {
    expect(nearWords({ ts: 0, path: 7, below }, 2000)).toBe(words)
  })

  it('say of a reason they do not know that the day is not offered', () => {
    expect(refusedWords('locked')).toBe('kept unseen until the tool has been tested on it')
    expect(refusedWords('a_word_of_tomorrow')).toBe('What if does not offer it')
  })
})
