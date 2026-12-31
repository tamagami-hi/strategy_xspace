export type Term = readonly [term: string, meaning: string]

const PATHS: Term = ['Paths', 'Ways the rest of the day could go, 2,000 of them. Each follows the index of one past day from this minute on, brought to the size expected today; days with a similar India VIX are taken more often. None of them is a forecast.']
const LAST_CANDLE: Term = ['Last candle', 'On a running day the candle of the minute still going on: it follows the newest price about once a second, while the paths wait for the next whole minute.']
const CLOUD: Term = ['Cloud', 'All paths together. Darker means more paths pass there.']
const BAND: Term = ['Band', 'The two outer thin lines. At any minute 98 of 100 paths lie between them.']
const MIDDLE: Term = ['Middle', 'At each minute half of the paths are above it and half below.']
const NORMAL: Term = ['Normal', 'The one path that runs nearest the middle of all.']
const EXTREMES: Term = ['Upper extreme / Lower extreme', 'The one path that runs nearest the upper / the lower edge of the band.']
const CLOSEST: Term = ['Closest paths', 'The paths whose average gap to the real index since the start is smallest.']
const AVERAGE_GAP: Term = ['Average gap', 'The mean distance in points between a path and the real index, every minute counted the same.']
const ATM: Term = ['ATM', "At the money, the strike nearest to the level that the options' own prices give the index at the expiry. The Chain marks the strike nearest to the index itself, so the two can be one strike apart."]
const STRADDLE: Term = ['Straddle', 'A call and a put of the same strike, bought or sold together.']
const IV: Term = ['IV', "Implied volatility, the yearly movement in percent that the option's price assumes."]
const INDIA_VIX: Term = ['India VIX', "The market's own volatility number for the next 30 days."]
const SPREAD: Term = ['Spread', 'The difference between the best buying and selling price.']
const SMILE: Term = ['Smile', 'IV strike by strike; strikes far from the index usually carry a higher IV.']
const DELTA: Term = ['Delta', 'How much the premium changes when the index moves one point.']
const GAMMA: Term = ['Gamma', 'How much delta itself changes when the index moves one point.']
const VEGA: Term = ['Vega', 'How much the premium changes when IV rises by one percentage point.']
const THETA: Term = ['Theta', 'What one day of passing time takes from the premium.']
const TIME_VALUE: Term = ['Time value', 'The part of a premium above what the option would pay if it expired now.']
const SETTLEMENT: Term = [
  'Settlement',
  'What an option is paid by when it expires: the average of the index over the last half hour. The paths take it from the minutes and the exchange from every trade, so an option that ends right at its strike can be paid a few rupees more or less than a path says.',
]
const PIVOT: Term = ['Pivot, R1 to R3, S1 to S3', 'Levels computed from the high, low and close of the day before.']
const TURN: Term = ['Turn', 'A hard move that takes back at least three quarters of itself.']

export const DICTIONARY: readonly (readonly [tab: string, terms: readonly Term[]])[] = [
  ['Charts', [PATHS, LAST_CANDLE, CLOUD, BAND, MIDDLE, NORMAL, EXTREMES, CLOSEST, ATM, STRADDLE, SETTLEMENT, IV, INDIA_VIX, PIVOT]],
  ['Lines', [AVERAGE_GAP]],
  ['Chain', [SPREAD]],
  ['Why', [SMILE, DELTA, GAMMA, VEGA, THETA]],
  ['Time', [TIME_VALUE]],
  ['Turns', [TURN]],
]
