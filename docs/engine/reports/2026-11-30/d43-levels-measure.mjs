const base = process.env.BASE
const day = process.env.DAY
const user = process.env.SSP_ADMIN_USERNAME
const password = process.env.SSP_ADMIN_PASSWORD
let cookie = ''
let csrf = ''

async function call(method, path, body) {
  const headers = { cookie, 'content-type': 'application/json' }
  if (csrf) headers['X-SSP-CSRF'] = csrf
  const response = await fetch(base + path, { method, headers, body: body ? JSON.stringify(body) : undefined })
  const set = response.headers.get('set-cookie')
  if (set) cookie = set.split(';')[0]
  const text = await response.text()
  if (!response.ok) throw new Error(`${method} ${path}: ${response.status} ${text}`)
  return text ? JSON.parse(text) : null
}

function listen(id) {
  const heard = []
  const controller = new AbortController()
  const done = (async () => {
    const response = await fetch(`${base}/api/v1/replays/${id}/stream`, { headers: { cookie }, signal: controller.signal })
    const reader = response.body.getReader()
    const decoder = new TextDecoder()
    let text = ''
    for (;;) {
      const { value, done } = await reader.read().catch(() => ({ done: true }))
      if (done) return
      text += decoder.decode(value, { stream: true })
      let end
      while ((end = text.indexOf('\n\n')) >= 0) {
        const block = text.slice(0, end)
        text = text.slice(end + 2)
        const event = block.split('\n').find((line) => line.startsWith('event: '))?.slice(7)
        const data = block.split('\n').find((line) => line.startsWith('data: '))?.slice(6)
        if (event && data) heard.push({ event, bytes: Buffer.byteLength(data), data, at: Date.now() })
      }
    }
  })()
  return { heard, stop: () => controller.abort(), done }
}

const wait = (ms) => new Promise((resolve) => setTimeout(resolve, ms))

await call('POST', '/api/v1/auth/login', { username: user, password })
csrf = (await call('GET', '/api/v1/auth/me')).csrf_token
const spec = JSON.parse(process.env.SPEC)
const made = await call('POST', '/api/v1/strategies', { name: 'levels measure', description: 'D43', spec })
const opened = await call('POST', '/api/v1/replays', {
  date: day,
  underlying: 'NIFTY',
  strategy: { strategy_id: made.id, strategy_version: 1, fill_model: 'next_touch', capital_paise: 50000000 },
})
const id = opened.replay_id
const { first_ts: first, last_ts: last } = opened.grid
const control = (body) => call('POST', `/api/v1/replays/${id}/control`, body)
const timed = async (body) => {
  const started = performance.now()
  await control(body)
  return performance.now() - started
}
const seekToEnd = await timed({ action: 'seek', ts: last })
await timed({ action: 'seek', ts: first })
const seekBackToEnd = []
for (let round = 0; round < 3; round += 1) {
  await control({ action: 'seek', ts: first })
  seekBackToEnd.push(await timed({ action: 'seek', ts: last }))
}
const whole = listen(id)
await wait(1500)
whole.stop()
const opening = whole.heard.find((each) => each.event === 'levels')
const parsed = opening ? JSON.parse(opening.data) : null
await control({ action: 'seek', ts: first + 3600 * 1000 })
const playing = listen(id)
await wait(500)
await control({ action: 'speed', speed: 60 })
await control({ action: 'play' })
await wait(10000)
await control({ action: 'pause' })
await wait(500)
playing.stop()
const played = playing.heard.filter((each) => each.event === 'levels' && !JSON.parse(each.data).from_start)
const sizes = played.map((each) => each.bytes)
const seconds = played.map((each) => JSON.parse(each.data).after.length + 1)
console.log(
  JSON.stringify(
    {
      day,
      grid_seconds: opened.grid.seconds,
      first_seek_to_end_ms: Math.round(seekToEnd),
      seek_back_to_end_ms: seekBackToEnd.map(Math.round),
      whole_event_bytes_at_end: opening?.bytes ?? null,
      whole_seconds: parsed ? parsed.after.length + 1 : null,
      whole_lines: parsed ? Object.keys(parsed.lines) : null,
      whole_steps: parsed ? parsed.steps.length : null,
      whole_marks: parsed ? parsed.marks.length : null,
      events_at_60x: sizes.length,
      event_bytes_at_60x_mean: sizes.length ? Math.round(sizes.reduce((a, b) => a + b, 0) / sizes.length) : null,
      event_bytes_at_60x_max: sizes.length ? Math.max(...sizes) : null,
      event_seconds_at_60x_mean: seconds.length ? +(seconds.reduce((a, b) => a + b, 0) / seconds.length).toFixed(1) : null,
    },
    null,
    1,
  ),
)
process.exit(0)
