import http from 'node:http';
import { zipBuffer } from './support.mjs';

const PAGE_PATH = '/all-reports-derivatives';

const row = (name, label = name) =>
  `<div class="report"><label><input type="checkbox" hidden data-name="${name}"><span></span></label>` +
  `<a data-link="/content/${name}">${label}</a></div>`;

const page = (rows, controls) => `<!doctype html><title>Reports</title><body><h1>Daily Reports</h1>
<div id="rows"></div>${controls}
<script>
setTimeout(() => { document.getElementById('rows').innerHTML = ${JSON.stringify(rows.join(''))}; }, 100);
document.getElementById('select-all')?.addEventListener('click', () => {
  document.querySelectorAll('input[data-name]').forEach((box) => { box.checked = true; });
});
document.getElementById('multi')?.addEventListener('click', (event) => {
  event.preventDefault();
  const picked = [...document.querySelectorAll('input[data-name]:checked')].map((box) => box.dataset.name);
  location.href = '/reports.zip?picked=' + encodeURIComponent(picked.join(','));
});
</script></body>`;

const MULTI_CONTROL = '<a id="multi" href="#">Multiple file Download</a>';
const SELECT_ALL_CONTROL = '<label id="select-all">Select All Reports</label>';

export const namedRowsPage = (names) => page(names.map((name) => row(name)), MULTI_CONTROL);
export const titledRowsPage = (titles) =>
  page(titles.map((title) => row(`report-${title}`, title)), `${SELECT_ALL_CONTROL}${MULTI_CONTROL}`);
export const pageWithoutControl = (names) => page(names.map((name) => row(name)), '');

export async function startFakeSite({ html, status = 200, serveZip = true }) {
  const visits = [];
  const picked = [];
  const server = http.createServer(async (request, response) => {
    const url = new URL(request.url, 'http://localhost');
    if (url.pathname === PAGE_PATH) {
      visits.push(url.pathname);
      response.writeHead(status, { 'content-type': 'text/html' });
      response.end(html);
      return;
    }
    if (url.pathname === '/reports.zip' && serveZip) {
      picked.push(...url.searchParams.get('picked').split(',').filter(Boolean));
      response.writeHead(200, {
        'content-type': 'application/zip',
        'content-disposition': 'attachment; filename="Reports-Daily-Multiple.zip"',
      });
      response.end(await zipBuffer({ 'ael_04112026.csv': 'ael' }));
      return;
    }
    response.writeHead(204);
    response.end();
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  return {
    url: `http://127.0.0.1:${server.address().port}${PAGE_PATH}`,
    visits,
    picked,
    close: () => new Promise((resolve) => server.close(resolve)),
  };
}
