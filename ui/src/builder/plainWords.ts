import { type Draft, type LegDraft, type LevelKind, WEEKDAYS, boundName } from './draft'
import { words } from './values'

const SHORTEST_RUN = 3
const WHOLE_MINUTE = /^(\d\d:\d\d):00$/

function listed(items: readonly string[], last = 'and') {
  return items.length < 2 ? items.join('') : `${items.slice(0, -1).join(', ')} ${last} ${items[items.length - 1]}`
}

function sentence(text: string) {
  return `${text.charAt(0).toUpperCase()}${text.slice(1)}.`
}

function time(text: string) {
  const name = boundName(text)
  if (name !== null) {
    return `parameter ${name}`
  }
  if (text.trim() === '') {
    return 'an unset time'
  }
  return WHOLE_MINUTE.exec(text)?.[1] ?? text
}

function value(text: string, shown: (text: string) => string) {
  const name = boundName(text)
  if (name !== null) {
    return `parameter ${name}`
  }
  return text.trim() === '' ? 'an unset value' : shown(text)
}

const rupees = (text: string) => value(text, (each) => `₹${each}`)
const plain = (text: string) => value(text, (each) => each)

function lots(text: string) {
  return text.trim() === '1' ? '1 lot' : `${plain(text)} lots`
}

function strikeRule(each: LegDraft) {
  switch (each.strike) {
    case 'ATM':
      return `ATM ${each.side}`
    case 'ITM':
    case 'OTM':
      return `${each.strike} ${plain(each.steps)} ${each.side}`
    case 'offset':
      return `ATM ${each.offset.startsWith('-') ? '−' : '+'} ${plain(each.offset.replace(/^[-+]/, ''))} ${each.side}`
    case 'exact':
      return `${rupees(each.strikeRupees)} ${each.side}`
    case 'chain':
      return `${each.side} picked on the chain`
    default:
      return `${each.side} ${priceRule(each)}`
  }
}

function priceRule(each: LegDraft) {
  switch (each.strike) {
    case 'premium_range':
      return `priced ${rupees(each.premiumFrom)} to ${rupees(each.premiumTo)}`
    case 'closest_premium':
      return `closest to ${rupees(each.premiumRupees)}`
    case 'premium_gte':
      return `priced at least ${rupees(each.premiumRupees)}`
    case 'premium_lte':
      return `priced at most ${rupees(each.premiumRupees)}`
    case 'straddle_width':
      return `at ${plain(each.widthMultiplier)} × the straddle ${each.widthDirection}`
    case 'closest_delta':
      return `of delta closest to ${plain(each.delta)}`
    default:
      return `of delta ${plain(each.deltaFrom)} to ${plain(each.deltaTo)}`
  }
}

function legWords(each: LegDraft) {
  const what = each.instrument === 'option' ? strikeRule(each) : each.instrument === 'future' ? `of the ${each.slot} future` : 'of the equity'
  return `${each.action} ${lots(each.lots)} ${what}`
}

function entryWait(draft: Draft) {
  switch (draft.entryKind) {
    case 'momentum':
      return ", once each leg's momentum is met"
    case 'overall_momentum':
      return `, once the combined premium moves ${draft.overallMove === 'points_up' ? 'up' : 'down'} by ${rupees(draft.overallMoveRupees)}`
    case 'range_breakout':
      return `, on a breakout of the ${time(draft.breakout.start)} to ${time(draft.breakout.end)} range`
    case 'condition':
      return `, when ${draft.expr.trim() === '' ? 'its expression' : draft.expr.trim()} turns true`
    default:
      return ''
  }
}

function entrySentence(draft: Draft) {
  const legs = draft.legs.length === 0 ? 'trade no leg' : listed(draft.legs.map(legWords))
  const when = draft.entry === 'at' ? `at ${time(draft.at)}` : `between ${time(draft.from)} and ${time(draft.to)}`
  return sentence(`${legs} on ${draft.underlying} ${when}${entryWait(draft)}`)
}

function level(kind: LevelKind, text: string, what: 'stop' | 'target') {
  const name = boundName(text)
  if (kind === 'none') {
    return null
  }
  if (name !== null) {
    return `a ${what} at parameter ${name}`
  }
  if (text.trim() === '') {
    return `an unset ${what}`
  }
  const amounts: Record<Exclude<LevelKind, 'none'>, string> = {
    pct: `a ${text}% ${what}`,
    points: `a ₹${text} ${what}`,
    premium: `a ${what} at ₹${text} premium`,
    expr: `a ${what} at ${text}`,
  }
  return amounts[kind]
}

export function legRisk(each: LegDraft) {
  const parts = [level(each.stopKind, each.stopValue, 'stop'), level(each.targetKind, each.targetValue, 'target')]
  const named = parts.filter((part) => part !== null)
  return named.length === 0 ? 'no stop or target' : listed(named)
}

function overallLevel(kind: string, text: string, what: 'stop' | 'target') {
  if (text.trim() === '') {
    return null
  }
  const amount = kind === 'mtm' ? `${rupees(text)} of MTM ${what === 'stop' ? 'loss' : 'profit'}` : `${plain(text)}% of the combined premium`
  return `an overall ${what} at ${boundName(text) === null ? amount : plain(text)}`
}

function overallRisk(draft: Draft) {
  const hybrid = { none: null, protect_profit: 'a hybrid stop that protects profit', cut_loss: 'a hybrid stop that cuts loss' }
  const target = draft.overallTargetKind === 'none' ? null : overallLevel(draft.overallTargetKind, draft.overallTarget, 'target')
  const parts = [overallLevel(draft.overallStopKind, draft.overallStop, 'stop'), target, hybrid[draft.hybridMode]]
  const named = parts.filter((part) => part !== null)
  return named.length === 0 ? 'no overall stop or target' : listed(named)
}

function riskSentence(draft: Draft) {
  const each = draft.legs.map(legRisk)
  const same = each.length > 0 && each.every((words) => words === each[0])
  const legs = same ? `${each[0]} on each leg` : draft.legs.map((one, index) => `leg ${one.id}: ${each[index]}`).join('; ')
  return sentence([legs, overallRisk(draft)].filter((part) => part !== '').join('; '))
}

function exitSentence(draft: Draft) {
  const holds = {
    intraday: `exits at ${time(draft.exitTime)}`,
    btst: `exits the next day at ${time(draft.exitNextDayAt)}`,
    positional: `enters at DTE ${plain(draft.entryDte)} and exits at DTE ${plain(draft.exitDte)} at ${time(draft.exitAt)}`,
  }
  const count = draft.exits.length
  const conditions = count === 0 ? '' : count === 1 ? ', or when its exit condition holds' : `, or when one of its ${count} exit conditions holds`
  return sentence(`${holds[draft.holding]}${conditions}`)
}

function dteWords(draft: Draft) {
  if (draft.dteEvery) {
    return 'every DTE'
  }
  const numbers = [...new Set([...draft.dte, ...words(draft.dteMore).map(Number)])].sort((one, two) => one - two)
  const run = numbers.length >= SHORTEST_RUN && numbers.every((each, index) => index === 0 || each === numbers[index - 1] + 1)
  return `DTE ${run ? `${numbers[0]} to ${numbers[numbers.length - 1]}` : listed(numbers.map(String))}`
}

function filterSentence(draft: Draft) {
  const days = draft.weekdays.length === WEEKDAYS.length ? 'every weekday' : `on ${listed(draft.weekdays)}`
  const at = draft.vixAt === 'entry' ? 'the entry' : "the day's open"
  const vix = draft.vixOp === 'off' ? [] : [`when India VIX is ${draft.vixOp} ${plain(draft.vixValue)} at ${at}`]
  const regimes = Object.entries(draft.regimes)
    .filter(([, kept]) => kept.length > 0)
    .map(([regime, kept]) => `${regime.replaceAll('_', ' ')} ${listed(kept, 'or')}`)
  const excluded = words(draft.excludedDates).length
  const left = excluded === 0 ? [] : [`${excluded} ${excluded === 1 ? 'date' : 'dates'} left out`]
  return sentence(`on ${[dteWords(draft), days, ...vix, ...regimes, ...left].join(', ')}`)
}

function slippageSentence(draft: Draft) {
  if (draft.slippage.trim() === '') {
    return 'Slippage unset.'
  }
  return boundName(draft.slippage) === null ? `Slippage ${draft.slippage}% of the premium.` : `Slippage ${plain(draft.slippage)}.`
}

export function inPlainWords(draft: Draft): string[] {
  const names = draft.parameters.map((each) => each.name).filter((name) => name !== '')
  const sweeps = names.length === 0 ? [] : [`Sweeps may vary ${listed(names)}.`]
  return [entrySentence(draft), riskSentence(draft), exitSentence(draft), filterSentence(draft), slippageSentence(draft), ...sweeps]
}
