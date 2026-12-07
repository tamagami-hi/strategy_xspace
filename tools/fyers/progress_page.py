PAGE = """<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>FYERS download</title>
<style>
:root { --bg: #ffffff; --fg: #1d2330; --muted: #5d6675; --line: #d9dde4;
  --done: #2f8f5b; --part: #e0a526; --none: #e6e8ec; --gap: #c0362c; --bar: #2f6fdb;
  --fails: #8b5cc7; }
@media (prefers-color-scheme: dark) {
  :root { --bg: #14171c; --fg: #e4e7ec; --muted: #9aa3b2; --line: #2c323b;
    --done: #3fb27a; --part: #d29b22; --none: #2a2f37; --gap: #ff6b5e; --bar: #5b8ff0;
    --fails: #a07ee8; }
}
body { margin: 0; padding: 1rem 1.25rem; background: var(--bg); color: var(--fg);
  font: 14px/1.4 system-ui, sans-serif; }
h1 { font-size: 1.2rem; margin: 0 0 .25rem; }
.muted { color: var(--muted); }
.bar { height: 1.1rem; background: var(--none); border-radius: .3rem; overflow: hidden; margin: .5rem 0; }
.bar div { height: 100%; background: var(--bar); }
table.stages { border-collapse: collapse; margin: .25rem 0 1rem; }
table.stages td { padding: .1rem .75rem .1rem 0; }
.legend span { display: inline-block; margin-right: 1rem; }
.sw { display: inline-block; width: .9rem; height: .9rem; border-radius: .2rem; vertical-align: -.15rem; margin-right: .3rem; }
.year { font-weight: 600; margin: 1rem 0 .25rem; }
.months { display: flex; flex-wrap: wrap; gap: 1rem; }
.month { width: 9.5rem; }
.month b { display: block; font-weight: 500; margin-bottom: .2rem; }
.grid { display: grid; grid-template-columns: repeat(5, 1fr); gap: 2px; }
.grid i { font-style: normal; font-size: .7rem; color: var(--muted); text-align: center; }
.d { position: relative; height: 1.4rem; border-radius: .2rem; font-size: .7rem; text-align: center;
  line-height: 1.4rem; background: transparent; }
.c { background: var(--done); color: #fff; } .p { background: var(--part); color: #111; }
.n { background: var(--none); } .f { background: var(--fails); color: #fff; } .h { background: transparent; color: var(--muted); text-decoration: line-through; }
.g::after { content: ""; position: absolute; top: 2px; right: 2px; width: 5px; height: 5px;
  border-radius: 50%; background: var(--gap); }
#problems { color: var(--gap); }
</style>
</head>
<body>
<h1>FYERS download</h1>
<div class="muted" id="when">Loading&hellip;</div>
<div class="bar"><div id="fill" style="width:0"></div></div>
<div id="overall"></div>
<div id="rate"></div>
<div id="storage"></div>
<table class="stages" id="stages"></table>
<div id="problems"></div>
<p class="muted">~ marks an estimate: until an underlying's expiry and contract lists are fetched,
an expiry's contracts are guessed as the mean of that underlying's fetched lists (today's master before any is fetched),
one request each, and each spot is counted back to 2017-07-03.
A series' windows before its first day on FYERS, where FYERS refuses its oldest windows, are not planned,
nor are refusals on an endpoint the download no longer asks.</p>
<label>Calendar for <select id="scope"></select></label>
<p class="legend">
<span><i class="sw c"></i>complete: every planned request covering the day is kept</span>
<span><i class="sw p"></i>partial</span><span><i class="sw n"></i>not started</span>
<span><i class="sw f"></i>only FYERS fails: every request still missing for the day was refused or errored when last asked, and is asked again on the next download</span>
<span class="muted">struck out: no NIFTY candles (a holiday)</span>
<span><i class="sw" style="background:var(--gap)"></i>dot: a gap logged in a spot, future or stock</span>
</p>
<div id="calendar"></div>
<script>
const names = {all: "all stages"};
const fmt = n => n.toLocaleString("en-IN");
const gb = n => (n / 1e9).toFixed(2) + " GB";
function rate(r) {
  if (!r) return "Requests: no count in _state/requests.json yet.";
  const pace = r.per_minute === null ? "requests a minute shown after a minute of readings"
    : fmt(r.per_minute) + " requests a minute over the last " + r.over_minutes + " min";
  return pace + "; " + fmt(r.today) + " requests on " + r.date + ".";
}
const when = (iso, day) => (iso.slice(0, 10) === day ? "" : iso.slice(0, 10) + " ") + iso.slice(11, 16);
function storage(st, failed, day) {
  const fault = failed ? "the count from " + when(failed.started, day) + " failed at " + when(failed.at, day) +
    ": " + failed.why + "; the next starts 10 min later." : "";
  if (!st) return "Storage: " + (fault || "the first count of the folders is running; its figures show here when it ends.");
  return "Storage, counted from " + when(st.started, day) + " to " + when(st.at, day) +
    " (the next count starts 10 min after one ends): raw answers " + gb(st.raw_bytes) +
    " compressed in " + fmt(st.raw_files) + " files" +
    (st.raw_plain_bytes === null ? "" : ", about " + gb(st.raw_plain_bytes) + " uncompressed (from 1 file in 100)") +
    "; .bin day files " + gb(st.day_bytes) + " in " + fmt(st.day_files) + " files; " + gb(st.raw_bytes + st.day_bytes) + " in all." +
    (fault ? " Since then " + fault : "");
}
function cell(snap, scope, i, day) {
  const s = snap.scopes[scope];
  const state = s.states[i];
  const el = document.createElement("div");
  el.className = "d " + (state === "." ? "" : state) + (s.gaps[i] ? " g" : "");
  el.textContent = day.getUTCDate();
  const parts = [day.toISOString().slice(0, 10)];
  if (state === "h") parts.push("no NIFTY candles");
  else if (state !== ".") parts.push({c: "complete", p: "partial", n: "not started", f: "only FYERS fails"}[state],
    fmt(s.done[i]) + " kept", fmt(s.pending[i]) + " to go" + (s.refused[i] ? " (" + s.refused[i] + " refused)" : ""));
  if (s.gaps[i]) parts.push("gaps in " + s.gaps[i] + " spot, future or stock series");
  if (s.option_gaps[i]) parts.push(s.option_gaps[i] + " options miss minutes");
  el.title = parts.join("\\n");
  return el;
}
function month(snap, scope, first, year, m) {
  const box = document.createElement("div");
  box.className = "month";
  const title = document.createElement("b");
  title.textContent = new Date(Date.UTC(year, m, 1)).toLocaleString("en", {month: "long", timeZone: "UTC"});
  box.appendChild(title);
  const grid = document.createElement("div");
  grid.className = "grid";
  for (const w of ["M", "T", "W", "T", "F"]) { const i = document.createElement("i"); i.textContent = w; grid.appendChild(i); }
  const start = new Date(Date.UTC(year, m, 1));
  for (let k = 0; k < (start.getUTCDay() + 6) % 7 && k < 5; k++) grid.appendChild(document.createElement("span"));
  for (let d = new Date(start); d.getUTCMonth() === m; d.setUTCDate(d.getUTCDate() + 1)) {
    const wd = d.getUTCDay();
    if (wd === 0 || wd === 6) continue;
    const i = Math.round((d - first) / 86400000);
    if (i < 0 || i >= snap.scopes[scope].states.length) { grid.appendChild(document.createElement("span")); continue; }
    grid.appendChild(cell(snap, scope, i, new Date(d)));
  }
  box.appendChild(grid);
  return box;
}
function render(snap) {
  const scope = document.getElementById("scope");
  if (!scope.options.length) {
    for (const s of ["all", "1", "2", "3", "4", "5"]) {
      const st = snap.stages.find(x => String(x.number) === s);
      scope.add(new Option(st ? "stage " + s + ", " + st.name : names[s], s));
    }
    scope.value = location.hash.slice(1) || snap.current;
    scope.onchange = () => { location.hash = scope.value; render(window.last); };
  }
  const t = snap.total;
  const pct = t.planned ? Math.min(100, 100 * t.done / t.planned) : 0;
  document.getElementById("fill").style.width = pct.toFixed(1) + "%";
  document.getElementById("overall").textContent = fmt(t.done) + " of " + (t.estimated ? "~" : "") +
    fmt(t.planned) + " requests kept (" + pct.toFixed(1) + "%)";
  document.getElementById("when").textContent = "Plan day " + snap.plan_day + ", masters " + (snap.masters || "none") +
    ", read " + snap.at + "; the next reading shows as soon as it is ready.";
  document.getElementById("rate").textContent = rate(snap.requests);
  document.getElementById("storage").textContent = storage(snap.storage, snap.storage_failed, snap.at.slice(0, 10));
  document.getElementById("stages").innerHTML = "";
  for (const s of snap.stages) {
    const row = document.getElementById("stages").insertRow();
    row.insertCell().textContent = "Stage " + s.number + ": " + s.name;
    row.insertCell().textContent = fmt(s.done) + " of " + (s.at_least ? "at least " : s.estimated ? "~" : "") + fmt(s.planned) +
      (s.refused ? ", " + fmt(s.refused) + " refused, asked again on the next download" : "") +
      (s.expiries ? "; contract lists fetched for " + fmt(s.lists) + " of " + fmt(s.expiries) + " expiries listed" : "");
  }
  document.getElementById("problems").textContent = snap.problems.join(" ");
  const box = document.getElementById("calendar");
  box.innerHTML = "";
  const first = new Date(snap.first_day + "T00:00:00Z"), last = new Date(snap.last_day + "T00:00:00Z");
  for (let y = last.getUTCFullYear(); y >= first.getUTCFullYear(); y--) {
    const head = document.createElement("div"); head.className = "year"; head.textContent = y; box.appendChild(head);
    const row = document.createElement("div"); row.className = "months"; box.appendChild(row);
    for (let m = 0; m < 12; m++) {
      const at = Date.UTC(y, m, 1);
      if (at < Date.UTC(first.getUTCFullYear(), first.getUTCMonth(), 1) || at > last) continue;
      row.appendChild(month(snap, scope.value, first, y, m));
    }
  }
}
const feed = new EventSource("events");
feed.onmessage = event => { window.last = JSON.parse(event.data); render(window.last); };
feed.onerror = () => {
  document.getElementById("when").textContent = "Lost the progress server; the page reconnects by itself.";
};
feed.addEventListener("end", () => {
  feed.close();
  document.getElementById("when").textContent = "The progress server stopped; run progress.sh again to see it.";
});
</script>
</body>
</html>
"""
