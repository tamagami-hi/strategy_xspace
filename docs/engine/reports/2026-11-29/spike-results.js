async (page) => {
  const p = page.context().pages().find((x) => x.url().includes('strategyspace.beonedge.in'))
  const sweeps = {
    'z NIFTY call': '01a2244a-8457-775a-bcd6-c18365068744',
    'z NIFTY put': '01a2244a-86a2-72d4-aac2-17c08cbc4eca',
    'z SENSEX call': '01a2244a-890f-7615-b8bd-f96205f2a72a',
    'z SENSEX put': '01a2244a-8b63-727d-b767-cb0b6d2c85ef',
    'raw NIFTY call': '01a2244a-8de9-7259-811b-749259a2901a',
    'raw NIFTY put': '01a2244a-9191-73ff-83be-9164c3c08960',
  }
  return p.evaluate(async (sweeps) => {
    const j = async (u) => {
      for (let i = 0; i < 20; i += 1) {
        const r = await fetch(u)
        if (r.status === 429) { await new Promise((ok) => setTimeout(ok, 1500)); continue }
        if (!r.ok) return { error: r.status, body: (await r.text()).slice(0, 300) }
        return r.json()
      }
      return { error: 429 }
    }
    const v = (m, k) => { const x = m?.[k]; return x === null || x === undefined ? null : (typeof x === 'object' ? x.value ?? null : x) }
    const rupees = (paise) => (paise === null ? null : Math.round(paise) / 100)
    const out = {}
    for (const [name, id] of Object.entries(sweeps)) {
      const s = await j(`/api/v1/sweeps/${id}`)
      const t = await j(`/api/v1/sweeps/${id}/trials?limit=50`)
      const items = t.items ?? t.trials ?? []
      const trials = []
      for (const tr of items) {
        const m = tr.metrics ?? {}
        const row = { params: tr.parameters, trades: v(m, 'trades'), daysTraded: v(m, 'days_traded'), daysTotal: v(m, 'days_total'), net: rupees(v(m, 'net_pnl')), gross: rupees(v(m, 'gross_pnl')), winRate: v(m, 'win_rate'), run: tr.run_id }
        if (row.trades && tr.run_id) {
          const tradesPage = await j(`/api/v1/runs/${tr.run_id}/trades?limit=500`)
          const rows = tradesPage.items ?? tradesPage.trades ?? []
          const hours = {}
          const days = new Set()
          for (const x of rows) {
            const at = x.entry_ts ?? x.entry_time ?? x.opened_ts ?? null
            if (at) {
              const ist = new Date(Number(at) + 19800000).toISOString()
              days.add(ist.slice(0, 10))
              const h = ist.slice(11, 13)
              hours[h] = (hours[h] ?? 0) + 1
            }
          }
          row.entryHours = hours
          row.tradeDays = days.size
          row.firstTradeKeys = rows[0] ? Object.keys(rows[0]).slice(0, 30) : []
        }
        trials.push(row)
      }
      out[name] = { status: s.status ?? s.job?.status ?? s.error, progress: s.job?.progress ?? s.progress ?? null, trialsDone: items.length, trials }
    }
    return out
  }, sweeps)
}
