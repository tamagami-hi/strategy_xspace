async (page) => {
  const p = page.context().pages().find((x) => x.url().includes('strategyspace.beonedge.in'))
  return p.evaluate(async () => {
    const me = await (await fetch('/api/v1/auth/me')).json()
    const csrf = me.csrf_token
    const send = async (method, path, body) => {
      const r = await fetch(path, { method, headers: { 'Content-Type': 'application/json', Accept: 'application/json', 'X-SSP-CSRF': csrf }, body: JSON.stringify(body) })
      const text = await r.text()
      let json = null
      try { json = JSON.parse(text) } catch { json = text }
      return { status: r.status, json }
    }
    const leg = (id, side, action, selection) => ({
      id,
      instrument: { type: 'option', side },
      action,
      lots: 1,
      strike: { type: 'strike_type', selection },
      risk: { stop_loss: null, target: null, trailing: null, timed_trailing: null, lock_and_trail: null, check_on: { type: 'ltp' } },
      reentry: null,
      momentum: null,
      on_stop_loss: { open_lazy: [] },
      on_target: { open_lazy: [] },
    })
    const times = []
    for (let m = 9 * 60 + 20; m <= 14 * 60 + 50; m += 15) times.push(`${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}:00`)
    const S = 'straddle("atm")'
    const trail = (n) => `${S} crosses_above 1.02 * ema(${S}, ${n})`
    const arms = {
      trail: { parameters: { n: { value: 780, sweep: { values: [480, 780, 1260, 2040, 3300, 5340] } } }, exits: [trail('param("n")')], risk: null, words: 'exit when the ATM straddle crosses back above 1.02 x its EMA of n seconds (8, 13, 21, 34, 55, 89 minutes)' },
      tier: { parameters: { lock: { value: 1000, sweep: { values: [500, 1000, 2000] } } }, exits: [`(mtm >= param("lock") and ${trail(780)}) or ${trail(3300)}`], risk: null, words: 'exit on the 55-minute line, or on the 13-minute line once MTM is at least lock rupees' },
      stop: { parameters: { sl: { value: 50, sweep: { values: [50, 100] } } }, exits: [], risk: 'sl', words: 'an overall stop at sl% of the premium taken in, no exit condition' },
    }
    const doc = (name, description, arm, spike) => ({
      schema_version: 1,
      name,
      description,
      kind: 'builder',
      underlying: { type: 'index', name: 'NIFTY' },
      session: { start: '09:15:00', end: '15:30:00' },
      strategy_type: { type: 'intraday' },
      capital: { source: 'run' },
      selection_price: 'ltp',
      on_unresolved_leg: 'skip_day',
      parameters: spike
        ? { k: { value: 3 }, ...arm.parameters }
        : { entry_time: { value: '09:20:00', sweep: { values: times } }, ...arm.parameters },
      timing: spike
        ? { entry: { between: ['09:20:00', '15:00:00'] }, exit_time: '15:15:00', no_reentry_after: '15:00:00' }
        : { entry: { at: { param: 'entry_time' } }, exit_time: '15:15:00', no_reentry_after: '15:00:00' },
      filters: { dte: null, weekdays: null, vix: null, regimes: null, excluded_dates: null },
      legs: [leg('pe_short', 'PE', 'sell', 'ATM'), leg('pe_hedge', 'PE', 'buy', 'OTM4')],
      lazy_legs: [],
      leg_settings: { square_off: 'partial', trail_to_breakeven: null },
      overall_risk: arm.risk
        ? { stop_loss: { type: 'premium_pct', value: { param: arm.risk } }, target: null, trailing: null, lock_and_trail: null, daily_limits: null, hybrid_stop_loss: null, check_on: { type: 'ltp' } }
        : null,
      overall_reentry: null,
      entry: spike
        ? { type: 'condition', expr: 'spike("atm_iv", 15m, 20, 5m).up >= param("k") and spot < ago(spot, 15m)', max_entries: 1 }
        : { type: 'at_time' },
      exit_conditions: arm.exits.map((expr) => ({ expr, exit: 'all' })),
      slippage: { pct_of_premium: null },
    })
    const specs = []
    for (const [key, arm] of Object.entries(arms)) {
      specs.push(doc(`TEST spike exit ${key} NIFTY put credit`, `Exit test on the spike put credit (k = 3, spot down over 15m, one entry a day): ${arm.words}; sell ATM PE, buy OTM4 PE, exit 15:15 at the latest; made by Claude for the exit test, 2026-11-30.`, arm, true))
      specs.push(doc(`TEST null exit ${key} NIFTY put credit`, `Random-entry null for the exit test: the same put credit at entry_time (every 15 minutes, 09:20 to 14:50) with the same exit: ${arm.words}; made by Claude for the exit test, 2026-11-30.`, arm, false))
    }
    const out = []
    for (const spec of specs) {
      const valid = await send('POST', '/api/v1/strategies/validate', { spec })
      if (valid.status !== 200) { out.push({ name: spec.name, validate: valid }); continue }
      if (valid.json?.errors?.length) { out.push({ name: spec.name, errors: valid.json.errors }); continue }
      const made = await send('POST', '/api/v1/strategies', { name: spec.name, description: spec.description, spec })
      if (made.status !== 201) { out.push({ name: spec.name, create: made }); continue }
      const sweep = await send('POST', '/api/v1/sweeps', {
        strategy_id: made.json.id,
        strategy_version: made.json.version,
        kind: 'grid',
        objective: 'net_pnl',
        name: `${spec.name} sweep`,
        date_from: '2026-10-12',
        date_to: '2026-11-27',
        data_mode: 'per_second',
        bar_timeframe: null,
        fill_model: 'next_touch',
        fill_delay_seconds: 1,
        capital_paise: 50000000,
        brokerage_plan_id: null,
        include_untrusted_days: false,
      })
      out.push({ name: spec.name, strategy_id: made.json.id, warnings: valid.json.warnings, sweep: { status: sweep.status, id: sweep.json?.id ?? sweep.json?.sweep_id, body: sweep.status >= 300 ? sweep.json : undefined } })
    }
    return { times: times.length, out }
  })
}
