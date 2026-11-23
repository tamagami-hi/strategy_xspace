import http from 'node:http';
import { zipBuffer } from './support.mjs';

const PAGE_PATH = '/all-reports-derivatives';
const MONTHS = ['Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec'];
const SPAN_ROWS = ['Begin of day', '1st intra-day', '2nd intra-day', '3rd intra-day', '4th intra-day', 'End of day'];
const ROWS = [
  ...SPAN_ROWS.map((kind) => `F&O - Span Risk Parameter File (${kind})`),
  'F&O - Daily Volatility',
  'F&O - Daily Settlement Prices',
  'F&O - Security in ban period',
  'F&O - Exposure Limit file',
  'F&O-Contract wise ELM file',
  'F&O - UDiFF Common Bhavcopy Final (zip)',
  'F&O-MII - Contract File (.gz) (NSE Exclusive contract)',
  'F&O-MII - Contract File (.gz) (NSE and BSE Exclusive Contract)',
  'F&O-NCL Contract Delta (csv)',
];
const OTHERS = ['F&O - Market Activity Report', 'F&O-MII - Spd Contract File (.gz)', 'F&O - Category-wise Turnover'];
const DISCONTINUED = ['Bhavcopy(csv)', 'Common Bhavcopy(csv)'];

const compact = (date) => {
  const [year, month, day] = date.split('-');
  return `${day}${month}${year}`;
};

const script = ({ unavailable, challengeAfter, lateCalendarMs, readyAfterMs, notFoundFor }) => `
const unavailable = ${JSON.stringify(unavailable)};
const notFoundFor = ${JSON.stringify(notFoundFor)};
const challengeAfter = ${challengeAfter};
const tab = String(Math.random());
let downloads = 0;
let tickedAt = 0;
const months = ${JSON.stringify(MONTHS)};
const input = document.getElementById('cr_deriv_equity_archives_date');
const picker = document.querySelector('.gj-picker');
setTimeout(() => input.setAttribute('data-guid', 'guid-1'), ${lateCalendarMs});
const body = picker.querySelector('[role="body"]');
const iso = (y, m, d) => y + '-' + String(m + 1).padStart(2, '0') + '-' + String(d).padStart(2, '0');
const isoOfShown = (shown) => {
  const [day, month, year] = shown.split('-');
  return year + '-' + String(months.indexOf(month) + 1).padStart(2, '0') + '-' + day;
};
function render() {
  const month = Number(picker.getAttribute('month')), year = Number(picker.getAttribute('year'));
  body.innerHTML = '<div data-role="navigator"><div><i class="left">&lsaquo;</i></div><div data-role="period">' + months[month] + ' ' + year + '</div><div><i class="right">&rsaquo;</i></div></div><table><tbody></tbody></table>';
  const total = new Date(year, month + 1, 0).getDate();
  let row = '';
  for (let day = 1; day <= total; day += 1) {
    const closed = unavailable.includes(iso(year, month, day));
    row += '<td class="' + (closed ? 'disabled' : 'current-month') + '" day="' + day + '" month="' + month + '" year="' + year + '"><div>' + day + '</div></td>';
  }
  body.querySelector('tbody').innerHTML = '<tr>' + row + '</tr>';
  body.querySelectorAll('[data-role="navigator"] > div').forEach((cell, at) => {
    if (cell.dataset.role === "period") return;
    cell.onclick = () => {
      const moved = new Date(year, month + (at === 0 ? -1 : 1), 1);
      picker.setAttribute('month', moved.getMonth());
      picker.setAttribute('year', moved.getFullYear());
      render();
    };
  });
  body.querySelectorAll('td:not(.disabled) div').forEach((cell) => {
    cell.onclick = () => {
      const td = cell.parentElement;
      input.value = String(td.getAttribute('day')).padStart(2, '0') + '-' + months[Number(td.getAttribute('month'))] + '-' + td.getAttribute('year');
      picker.style.display = 'none';
      document.querySelectorAll('.reportsDownload input').forEach((box) => { box.checked = false; });
    };
  });
}
document.querySelector('a[href="#cr_deriv_equity_archives"]').onclick = (event) => {
  event.preventDefault();
  document.getElementById('cr_deriv_equity_archives').style.display = 'block';
};
document.querySelector('.gj-datepicker button').onclick = () => {
  const open = picker.style.display !== 'none';
  picker.style.display = open ? 'none' : 'block';
  if (!open) render();
};
document.querySelector('#cr_deriv_equity_archives').addEventListener('change', () => { tickedAt = Date.now(); });
document.querySelector('input.check_uncheck').onchange = (event) => {
  document.querySelectorAll('.reportsDownload input').forEach((box) => { box.checked = event.target.checked; });
};
document.getElementById('cr_deriv_equity_archives_downloadbtn').onclick = (event) => {
  event.preventDefault();
  if (Date.now() - tickedAt < ${readyAfterMs}) return;
  if (notFoundFor.includes(isoOfShown(input.value))) {
    setTimeout(() => {
      const snack = document.getElementById('error-snackbar');
      snack.textContent = 'Not Found, may be some files are unavailable';
      snack.className = 'show';
    }, 300);
    return;
  }
  const picked = document.querySelectorAll('.reportsDownload input:checked').length;
  location.href = '/archive.zip?tab=' + tab + '&date=' + encodeURIComponent(input.value) + '&picked=' + picked;
  downloads += 1;
  if (challengeAfter === downloads) {
    document.title = 'Just a moment';
  }
};
`;

const rowsHtml = [
  ...[...ROWS, ...OTHERS].map((name) => `<div class="reportsDownload"><label>${name}<input type="checkbox"></label></div>`),
  ...DISCONTINUED.map(
    (name) =>
      `<div class="reportsDownload"><label>${name}<input type="checkbox"></label><p>Discontinued w.e.f July 08,2024. Refer NSE Circular No. 62424. Switch to F&O-UDiFF Common Bhavcopy Final(zip)</p></div>`,
  ),
].join('');

const page = (options) => `<!doctype html><title>Reports</title><body>
<div><input type="checkbox" hidden><input type="checkbox" hidden></div>
<a href="#cr_deriv_equity_archives">Archives</a>
<div id="cr_deriv_equity_archives" style="display:none">
  <span class="gj-datepicker"><input id="cr_deriv_equity_archives_date" value="Select Date" readonly><button type="button">calendar</button></span>
  <label>Select All Reports <input type="checkbox" class="check_uncheck"></label>
  <a id="cr_deriv_equity_archives_downloadbtn" href="#">Multiple file Download</a>
  ${rowsHtml}
</div>
<div id="error-snackbar"></div>
<div class="gj-picker" guid="guid-1" month="10" year="2026" style="display:none"><div role="body"></div></div>
<script>${script(options)}</script></body>`;

const isoOf = (shown) => {
  const [day, month, year] = shown.split('-');
  return `${year}-${String(MONTHS.indexOf(month) + 1).padStart(2, '0')}-${day}`;
};

export async function startArchiveSite({
  unavailable = [],
  challengeAfter = 0,
  wrongDate = {},
  entries = {},
  lateCalendarMs = 0,
  readyAfterMs = 0,
  slowMs = 0,
  failFor = null,
  notFoundFor = [],
} = {}) {
  const requested = [];
  const load = { active: 0, most: 0, overlaps: 0, tabs: new Set() };
  const busy = new Map();
  const server = http.createServer(async (request, response) => {
    const url = new URL(request.url, 'http://localhost');
    if (url.pathname === PAGE_PATH) {
      response.writeHead(200, { 'content-type': 'text/html' });
      response.end(page({ unavailable, challengeAfter, lateCalendarMs, readyAfterMs, notFoundFor }));
      return;
    }
    if (url.pathname === '/archive.zip') {
      const date = isoOf(url.searchParams.get('date'));
      requested.push({ date, picked: Number(url.searchParams.get('picked')) });
      const given = wrongDate[date] ?? date;
      const tab = url.searchParams.get('tab');
      load.tabs.add(tab);
      if (busy.get(tab)) load.overlaps += 1;
      busy.set(tab, true);
      load.active += 1;
      load.most = Math.max(load.most, load.active);
      response.once('close', () => {
        busy.set(tab, false);
        load.active -= 1;
      });
      response.writeHead(200, {
        'content-type': 'application/zip',
        'content-disposition': `attachment; filename="Reports-Archives-Multiple-${compact(given)}.zip"`,
      });
      if (failFor === date) {
        response.write('not a whole zip');
        setTimeout(() => response.destroy(), 200);
        return;
      }
      const body = await zipBuffer(entries[date] ?? { [`ael_${compact(date)}.csv`]: 'ael' });
      response.write(body.subarray(0, 1));
      await new Promise((resolve) => setTimeout(resolve, slowMs));
      response.end(body.subarray(1));
      return;
    }
    response.writeHead(204);
    response.end();
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  return {
    url: `http://127.0.0.1:${server.address().port}${PAGE_PATH}`,
    requested,
    load,
    close: () => new Promise((resolve) => server.close(resolve)),
  };
}
