async (page) => {
  const ctx = page.context()
  let p = ctx.pages().find((x) => x.url().includes('strategyspace.beonedge.in'))
  if (!p) p = await ctx.newPage()
  if (!p.url().includes('strategyspace.beonedge.in')) await p.goto('https://strategyspace.beonedge.in/')
  await p.waitForTimeout(1500)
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
    const doc = (name, description, underlying, side, expr, parameters) => ({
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
      parameters,
      timing: { entry: { between: ['09:20:00', '15:00:00'] }, exit_time: '15:15:00', no_reentry_after: '15:00:00' },
      filters: { dte: null, weekdays: null, vix: null, regimes: null, excluded_dates: null },
      legs: side === 'CE'
        ? [leg('ce_short', 'CE', 'sell', 'ATM'), leg('ce_hedge', 'CE', 'buy', 'OTM4')]
        : [leg('pe_short', 'PE', 'sell', 'ATM'), leg('pe_hedge', 'PE', 'buy', 'OTM4')],
      lazy_legs: [],
      leg_settings: { square_off: 'partial', trail_to_breakeven: null },
      overall_risk: null,
      overall_reentry: null,
      entry: { type: 'condition', expr, max_entries: 3 },
      exit_conditions: [],
      slippage: { pct_of_premium: null },
    })
    const k = { k: { value: 3, sweep: { values: [2, 3, 4, 5] } } }
    const pct = { pct: { value: 5, sweep: { values: [3, 5, 8] } } }
    const zUp = 'spike("atm_iv", 15m, 20, 5m).up >= param("k")'
    const raw = '(straddle("min") / lowest(straddle("min"), 30m) - 1) * 100 >= param("pct")'
    const specs = []
    for (const u of ['NIFTY', 'SENSEX']) {
      specs.push(doc(`TEST spike z ${u} call credit`, 'Test of SPEC-9: ATM IV spike score over 15m at or above k, spot up over 15m: sell ATM CE, buy OTM4 CE; exit 15:15; made by Claude for the spike test, 2026-11-29.', u, 'CE', `${zUp} and spot > ago(spot, 15m)`, k))
      specs.push(doc(`TEST spike z ${u} put credit`, 'Test of SPEC-9: ATM IV spike score over 15m at or above k, spot down over 15m: sell ATM PE, buy OTM4 PE; exit 15:15; made by Claude for the spike test, 2026-11-29.', u, 'PE', `${zUp} and spot < ago(spot, 15m)`, k))
    }
    specs.push(doc('TEST Spike rule NIFTY call credit', 'Test: Spike\'s raw rule, min straddle at least pct% above its 30m low, spot up over 15m: sell ATM CE, buy OTM4 CE; exit 15:15; made by Claude for the spike test, 2026-11-29.', 'NIFTY', 'CE', `${raw} and spot > ago(spot, 15m)`, pct))
    specs.push(doc('TEST Spike rule NIFTY put credit', 'Test: Spike\'s raw rule, min straddle at least pct% above its 30m low, spot down over 15m: sell ATM PE, buy OTM4 PE; exit 15:15; made by Claude for the spike test, 2026-11-29.', 'NIFTY', 'PE', `${raw} and spot < ago(spot, 15m)`, pct))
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
        date_from: '2026-07-23',
        date_to: '2026-11-27',
        data_mode: 'per_second',
        bar_timeframe: null,
        fill_model: 'next_touch',
        fill_delay_seconds: 1,
        capital_paise: 50000000,
        brokerage_plan_id: null,
        include_untrusted_days: false,
      })
      out.push({ name: spec.name, strategy_id: made.json.id, warnings: valid.json.warnings, sweep })
    }
    return out
  })
}
