async (page) => {
  const ctx = page.context()
  let p = ctx.pages().find((x) => x.url().includes('strategyspace.beonedge.in'))
  if (!p) p = await ctx.newPage()
  await p.waitForTimeout(500)
  const dates = ['2026-10-29', '2026-11-06', '2026-11-13', '2026-11-20', '2026-11-25', '2026-11-26', '2026-11-27']
  return p.evaluate(async (dates) => {
    const me = await (await fetch('/api/v1/auth/me')).json()
    const csrf = me.csrf_token
    const j = async (u) => {
      for (let i = 0; i < 20; i += 1) {
        const r = await fetch(u)
        if (r.status === 429) { await new Promise((ok) => setTimeout(ok, 1500)); continue }
        if (!r.ok) throw new Error(`${u} ${r.status}`)
        return r.json()
      }
      throw new Error('429s')
    }
    const out = []
    for (const D of dates) {
      const opened = await fetch('/api/v1/replays', { method: 'POST', headers: { 'Content-Type': 'application/json', 'X-SSP-CSRF': csrf }, body: JSON.stringify({ date: D, underlying: 'NIFTY' }) })
      if (!opened.ok) { out.push({ D, skipped: opened.status }); continue }
      const o = await opened.json()
      try {
        const open = Date.parse(`${D}T09:15:00+05:30`)
        const row = { D, lastSecond: new Date(o.grid.last_ts + 19800000).toISOString().slice(11, 19), gaps: o.grid.gaps.length }
        for (const of of ['spot', 'atm_straddle', 'atm_iv']) {
          const s = await j(`/api/v1/replays/${o.replay_id}/series?of=${of}`)
          const lastKnown = new Map()
          s.after.forEach((a, i) => {
            const t = s.from_ts + a * 1000
            const m = Math.floor((t - open) / 60000)
            if (m >= 0 && s.value[i] !== null) lastKnown.set(m, s.value[i])
          })
          const missing = []
          for (let m = 0; m < 385; m += 1) if (!lastKnown.has(m)) missing.push(m)
          const hm = (m) => { const x = 9 * 60 + 15 + m; return `${String(Math.floor(x / 60)).padStart(2, '0')}:${String(x % 60).padStart(2, '0')}` }
          const flatAfter1530 = [375, 376, 377, 378, 379, 380, 381, 382, 383, 384].filter((m) => lastKnown.has(m) && lastKnown.get(m) === lastKnown.get(m - 1)).length
          row[of] = { minutesKnown: lastKnown.size, missingFirst10: missing.slice(0, 10).map(hm), missingCount: missing.length, knownAfter1530: [375, 376, 377, 378, 379, 380, 381, 382, 383, 384].filter((m) => lastKnown.has(m)).length, flatAfter1530 }
        }
        out.push(row)
      } finally {
        await fetch(`/api/v1/replays/${o.replay_id}`, { method: 'DELETE', headers: { 'X-SSP-CSRF': csrf } })
      }
    }
    return out
  }, dates)
}
