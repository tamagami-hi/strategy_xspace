import { describe, expect, it } from 'vitest'
import { factsOf } from '../../../src/results/summary/facts'
import type { TileBasis } from '../../../src/results/tileViews'
import { CAPITAL, paise, plain, straddle } from './made'

const BASIS: TileBasis = { capitalPaise: CAPITAL, days: null, trials: null }

function shown(extra: Record<string, unknown> = {}, labels: string[] = [], range: [number, number] | null = [-1.139, 3.5015]) {
  const facts = factsOf(straddle(extra, labels), BASIS, range)
  return Object.fromEntries(facts.map((fact) => [fact.label, fact]))
}

describe('the eight figures of the first page', () => {
  it('lists the eight in the agreed order', () => {
    expect(factsOf(straddle(), BASIS, null).map((fact) => fact.label)).toEqual([
      'Net profit',
      'Win rate',
      'Average win and loss',
      'Profit factor',
      'Biggest fall',
      'Sharpe ratio',
      'Calmar ratio',
      'Winning and losing runs',
    ])
  })

  it('gives each its value and what it means in plain words', () => {
    const facts = shown()
    const said = Object.fromEntries(Object.entries(facts).map(([label, fact]) => [label, [fact.value, ...fact.meaning]]))
    expect(said).toEqual({
      'Net profit': ['₹54,532', 'Over 56 trades in 141 trading days', '₹974 for an average trade'],
      'Win rate': ['67.9%', '38 trades won, 18 lost'],
      'Average win and loss': [
        '₹3,354 / -₹4,051',
        'A loss is bigger than a win, so the win rate has to stay above 55%',
      ],
      'Profit factor': ['1.75', '₹1.75 won for every ₹1 lost'],
      'Biggest fall': ['-₹12,317', '4.1% of capital, 23 Jan to 24 Feb', 'Won back by 23 Mar'],
      'Sharpe ratio': ['1.45', 'Yearly return against its ups and downs', 'Could really be anywhere from -1.1 to 3.5'],
      'Calmar ratio': ['7.77', 'Yearly profit is 7.77 times the biggest fall'],
      'Winning and losing runs': ['9 / 3', 'Most wins in a row, most losses in a row'],
    })
    expect([facts['Net profit'].tone, facts['Biggest fall'].tone, facts['Win rate'].tone]).toEqual(['gain', 'loss', undefined])
  })

  it('says a win bigger than a loss the other way round, and counts trades that came out even', () => {
    const facts = shown({
      avg_win: paise(600_000, 20),
      avg_loss: paise(-200_000, 30),
      win_rate: { value: 20 / 56, n: 56, unit: 'ratio' },
    })
    expect(facts['Average win and loss'].meaning).toEqual([
      'A win is bigger than a loss, so a win rate above 25% makes money',
    ])
    expect(facts['Win rate'].meaning).toEqual(['20 trades won, 30 lost, 6 came out even'])
  })

  it('groups the digits of a long count, as the count beside it does', () => {
    const facts = shown({
      avg_win: paise(100_000, 1009),
      avg_loss: paise(-100_000, 1198),
      win_rate: { value: 1009 / 3407, n: 3407, unit: 'ratio' },
    })
    expect(facts['Win rate'].meaning).toEqual(['1,009 trades won, 1,198 lost, 1,200 came out even'])
  })

  it('says a fall that is not won back, and leaves out the share with no capital', () => {
    const open = paise(1_231_711, 141, { episode: { start: '2026-01-23', trough: '2026-02-24', recovery: null } })
    const facts = factsOf(straddle({ max_drawdown: open }), { ...BASIS, capitalPaise: null }, null)
    expect(facts[4].meaning).toEqual(['23 Jan to 24 Feb', 'Not won back yet'])
  })

  it('says a fall that began with the first trade fell from the first day', () => {
    const first = paise(725_183, 141, { episode: { start: null, trough: '2026-01-05', recovery: '2026-01-19' } })
    expect(factsOf(straddle({ max_drawdown: first }), { ...BASIS, capitalPaise: null }, null)[4].meaning).toEqual([
      'the first day to 5 Jan',
      'Won back by 19 Jan',
    ])
  })

  it('names the brokerage left out beside the net profit', () => {
    expect(shown({}, ['excl. brokerage'])['Net profit'].meaning).toContain('Brokerage is not in it')
  })

  it('says the net profit is at most what is shown when some of the brokerage is not known', () => {
    const net = shown({}, ['brokerage at least: no freeze quantity in force'])['Net profit']
    expect(net.value).toBe('at most ₹54,532')
    expect(net.meaning).toEqual([
      'Over 56 trades in 141 trading days',
      'at most ₹974 for an average trade',
      'Some of the brokerage is not known',
    ])
  })

  it('gives the dates of a fall their year when the run is of more than one', () => {
    const fall = paise(1_231_711, 700, { episode: { start: '2024-12-23', trough: '2025-02-24', recovery: '2026-03-23' } })
    const facts = factsOf(straddle({ max_drawdown: fall }), { ...BASIS, capitalPaise: null }, null, true)
    expect(facts[4].meaning).toEqual(['23 Dec 2024 to 24 Feb 2025', 'Won back by 23 Mar 2026'])
  })

  it('says a range open at one end is open', () => {
    const open = (range: [number | null, number | null]) => factsOf(straddle(), BASIS, range)[5].meaning[1]
    expect(open([-1.2, null])).toBe('Could really be anything from -1.2 up')
    expect(open([null, 3.5])).toBe('Could really be anything up to 3.5')
  })

  it('claims no range before the analysis gives one', () => {
    expect(shown({}, [], null)['Sharpe ratio'].meaning).toEqual(['Yearly return against its ups and downs'])
  })

  it('counts legs as legs in a run kept before positions', () => {
    const legs = straddle({ trades_counted: 'legs' })
    expect(factsOf(legs, BASIS, null)[1].meaning).toEqual(['38 legs won, 18 lost'])
  })

  it('keeps an unknown figure unknown, names what a missing one needs, and invents no meaning for either', () => {
    const facts = shown({ net_pnl: paise(null), sharpe: undefined, calmar: { value: null, n: 0, unit: 'number', needs: 'capital' } })
    expect(facts['Net profit'].value).toBe('unknown')
    expect(facts['Net profit'].tone).toBe('unknown')
    expect(facts['Net profit'].meaning).toEqual([])
    expect(facts['Sharpe ratio'].value).toBe('not computed yet')
    expect(facts['Calmar ratio'].value).toBe('needs capital')
  })

  it('says no losing trade rather than a profit factor of nothing', () => {
    const facts = shown({
      profit_factor: { value: null, n: 56, unit: 'ratio' },
      avg_loss: paise(null, 0),
      win_rate: { value: 1, n: 56, unit: 'ratio' },
      avg_win: paise(100_000, 56),
      calmar: plain(null),
    })
    expect(facts['Win rate'].meaning).toEqual(['56 trades won, 0 lost'])
    expect(facts['Average win and loss'].value).toBe('₹1,000 / no loss')
    expect(facts['Average win and loss'].meaning).toEqual([])
  })
})
