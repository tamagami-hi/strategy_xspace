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
    for (let m = 9 * 60 + 20; m <= 15 * 60; m += 5) times.push(`${String(Math.floor(m / 60)).padStart(2, '0')}:${String(m % 60).padStart(2, '0')}:00`)
    const doc = (name, description, underlying, side) => ({
      schema_version: 1,
      name,
      description,
      kind: 'builder',
      underlying: { type: 'index', name: underlying },
      session: { start: '09:15:00', end: '15:30:00' },
      strategy_type: { type: 'intraday' },
      capital: { source: 'run' },
      selection_price: 'ltp',
      on_unresolved_leg: 'skip_day',
      parameters: { entry_time: { value: '09:20:00', sweep: { values: times } } },
      timing: { entry: { at: { param: 'entry_time' } }, exit_time: '15:15:00', no_reentry_after: '15:00:00' },
      filters: { dte: null, weekdays: null, vix: null, regimes: null, excluded_dates: null },
      legs: side === 'CE'
        ? [leg('ce_short', 'CE', 'sell', 'ATM'), leg('ce_hedge', 'CE', 'buy', 'OTM4')]
        : [leg('pe_short', 'PE', 'sell', 'ATM'), leg('pe_hedge', 'PE', 'buy', 'OTM4')],
      lazy_legs: [],
      leg_settings: { square_off: 'partial', trail_to_breakeven: null },
      overall_risk: null,
      overall_reentry: null,
      entry: { type: 'at_time' },
      exit_conditions: [],
      slippage: { pct_of_premium: null },
    })
    const specs = []
    for (const u of ['NIFTY', 'SENSEX']) {
      for (const [side, word] of [['CE', 'call'], ['PE', 'put']]) {
        specs.push(doc(`TEST null ${u} ${word} credit`, `Random-entry null for the spike test: sell ATM ${side}, buy OTM4 ${side} at entry_time (every 5 minutes, 09:20 to 15:00), exit 15:15; made by Claude for the spike test, 2026-11-29.`, u, side))
      }
    }
    const out = []
    for (const spec of specs) {
      const valid = await send('POST', '/api/v1/strategies/validate', { spec })
      if (valid.status !== 200) { out.push({ name: spec.name, validate: valid }); continue }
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
