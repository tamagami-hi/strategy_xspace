import http from 'node:http';
import { readFile } from 'node:fs/promises';

const PAGE_PATH = '/DBIE/';
const EXPORT_PATH = '/export.xlsx';
const EXPORT_NAME = 'WSS Table No. 05 _ Ratios and Rates.xlsx';

const TABLE = `<table><thead><tr><th>Week Ended</th><th>Cash Reserve Ratio</th><th>Policy Repo Rate</th></tr></thead>
<tbody><tr><td>Nov 27, 2026</td><td>3</td><td>5.5</td></tr><tr><td>Nov 20, 2026</td><td>3</td><td>5.5</td></tr></tbody></table>`;

const page = (controls) => `<!doctype html><title>DBIE</title><body><h1>Database on Indian Economy</h1>
<div id="report"></div>
<script>
setTimeout(() => {
  document.getElementById('report').innerHTML = ${JSON.stringify(`${controls}${TABLE}`)};
  document.getElementById('export')?.addEventListener('click', () => { location.href = '${EXPORT_PATH}'; });
}, 100);
</script></body>`;

export const tablePage = page('<button id="export-all">Export All</button><button id="export" title="Page-wise export">Export</button>');
export const pageWithoutExport = page('<button id="export-all">Export All</button>');
export const emptyPage = '<!doctype html><title>DBIE</title><body><h1>Database on Indian Economy</h1><div>Loading</div></body>';
export const challengePage = '<!doctype html><title>Just a moment...</title><body>Verify you are human</body>';

export async function startFakeSite({ html, status = 200, exportFile }) {
  const visits = [];
  const server = http.createServer(async (request, response) => {
    const url = new URL(request.url, 'http://localhost');
    if (url.pathname === PAGE_PATH) {
      visits.push(url.pathname);
      response.writeHead(status, { 'content-type': 'text/html' });
      response.end(html);
      return;
    }
    if (url.pathname === EXPORT_PATH && exportFile) {
      response.writeHead(200, {
        'content-type': 'application/vnd.openxmlformats-officedocument.spreadsheetml.sheet',
        'content-disposition': `attachment; filename="${EXPORT_NAME}"`,
      });
      response.end(await readFile(exportFile));
      return;
    }
    response.writeHead(204);
    response.end();
  });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  return {
    url: `http://127.0.0.1:${server.address().port}${PAGE_PATH}#/dbie/wssreport5`,
    visits,
    exportName: EXPORT_NAME,
    close: () => new Promise((resolve) => server.close(resolve)),
  };
}
