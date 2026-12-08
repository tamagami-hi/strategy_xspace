import assert from 'node:assert/strict';
import { copyFile, mkdir, readFile, readdir, writeFile } from 'node:fs/promises';
import path from 'node:path';
import { test } from 'node:test';
import { EXIT, dateInIndia, runOnce } from '../run.mjs';
import { CHANGES, FAILURE, FILES, OBSERVATIONS } from '../store.mjs';
import { DBIE_EXPORT, WSS_DEC, WSS_OCT, dbieRows, withTempDir, writeDecisions, writeWorkbook } from './support.mjs';

const NOW = new Date('2026-12-12T03:30:00Z');
const SOURCE_URL = 'https://data.rbi.org.in/DBIE/#/dbie/wssreport5';
const DECISIONS = ['2026-08-06', '2026-10-07', '2026-12-04', '2027-02-05'];
const EXPORT_DIGEST = 'bc00960d8e4acaf981a3689d66b6cf2eabd3f3707c78c39733bf37aaa6291f68';

const downloading = (source) => async ({ dir }) => {
  await mkdir(dir, { recursive: true });
  const file = path.join(dir, 'WSS Table No. 05 _ Ratios and Rates.xlsx');
  await copyFile(source, file);
  return { file, sourceUrl: SOURCE_URL };
};

const noVisit = async () => {
  throw new Error('a visit was made');
};

async function run(dir, extra) {
  const lines = { log: [], warn: [] };
  const code = await runOnce({
    out: path.join(dir, 'out'),
    now: NOW,
    log: (line) => lines.log.push(line),
    warn: (line) => lines.warn.push(line),
    download: noVisit,
    ...extra,
    decisionsFile: extra.decisionsFile ?? (await writeDecisions(dir, DECISIONS)),
  });
  return { code, ...lines };
}

const observations = async (dir) =>
  (await readFile(path.join(dir, 'out', OBSERVATIONS), 'utf8')).trim().split('\n').map((line) => JSON.parse(line));
const changes = async (dir) => JSON.parse(await readFile(path.join(dir, 'out', CHANGES), 'utf8'));

test('a visit keeps the export by its sha256, writes one observation and the changes seen', () =>
  withTempDir(async (dir) => {
    const { code, log, warn } = await run(dir, { download: downloading(DBIE_EXPORT) });

    assert.equal(code, EXIT.done);
    assert.deepEqual(await readdir(path.join(dir, 'out', FILES)), [`${EXPORT_DIGEST}.xlsx`]);
    assert.deepEqual(await observations(dir), [
      {
        observed_on: '2026-12-12',
        week_ended: '2026-11-27',
        policy_repo_pct: 5.5,
        source_url: SOURCE_URL,
        fetched_at: '2026-12-12T03:30:00.000Z',
        sha256: EXPORT_DIGEST,
      },
    ]);
    assert.deepEqual(
      (await changes(dir)).map((change) => [change.rate_pct, change.effective_from, change.basis]),
      [[5.5, '2026-10-07', 'mpc_decision']],
    );
    assert.ok(log.includes('5.50% from 2026-10-07, the MPC decision'));
    assert.deepEqual(warn, []);
    assert.deepEqual((await readdir(path.join(dir, 'out'))).sort(), [CHANGES, FILES, OBSERVATIONS].sort());
  }));

test('each run appends one line, and a file already kept is kept once', () =>
  withTempDir(async (dir) => {
    await run(dir, { download: downloading(DBIE_EXPORT) });
    await run(dir, { download: downloading(DBIE_EXPORT) });

    assert.equal((await observations(dir)).length, 2);
    assert.equal((await readdir(path.join(dir, 'out', FILES))).length, 1);
  }));

test('changes come from every file kept, so weeks seen on earlier runs still count', () =>
  withTempDir(async (dir) => {
    await run(dir, { file: WSS_OCT });
    const { code } = await run(dir, { file: WSS_DEC });

    assert.equal(code, EXIT.done);
    assert.deepEqual(
      (await changes(dir)).map((change) => [change.effective_from, change.evidence.first_week_at_rate.week_ended]),
      [['2026-10-07', '2026-10-09']],
    );
  }));

test('a file given by the operator makes no visit and is named as its source', () =>
  withTempDir(async (dir) => {
    const { code } = await run(dir, { file: WSS_DEC });

    assert.equal(code, EXIT.done);
    const [observation] = await observations(dir);
    assert.equal(observation.source_url, `file://${WSS_DEC}`);
    assert.deepEqual(await changes(dir), []);
  }));

test('a move with no MPC decision between its weeks needs the operator', () =>
  withTempDir(async (dir) => {
    const decisionsFile = await writeDecisions(dir, ['2026-08-06', '2027-02-05']);

    const { code, warn } = await run(dir, { file: WSS_OCT, decisionsFile });

    assert.equal(code, EXIT.needsOperator);
    assert.deepEqual(
      (await changes(dir)).map((change) => [change.rate_pct, change.effective_from, change.basis]),
      [[5.5, null, 'unknown_date']],
    );
    assert.match(warn.join('\n'), /5\.25% to 5\.50%: no MPC decision date .*enter this row by hand/);
  }));

test('a list with no decision after today warns, and the run still succeeds', () =>
  withTempDir(async (dir) => {
    const decisionsFile = await writeDecisions(dir, ['2026-10-07', '2026-12-12']);

    const { code, warn } = await run(dir, { file: WSS_DEC, decisionsFile });

    assert.equal(code, EXIT.done);
    assert.deepEqual(warn, [
      "warning: mpc-dates.json holds no MPC decision date after 2026-12-12; add RBI's next dates with their press release",
    ]);
  }));

test('two files that disagree on a week need the operator', () =>
  withTempDir(async (dir) => {
    const first = await writeWorkbook(dir, 'first.xlsx', dbieRows([['2026-10-02', 5.25], ['2026-10-09', 5.5]]));
    const second = await writeWorkbook(dir, 'second.xlsx', dbieRows([['2026-10-09', 5.25], ['2026-10-16', 5.5]]));
    await run(dir, { file: first });

    const { code, warn } = await run(dir, { file: second });

    assert.equal(code, EXIT.needsOperator);
    assert.match(warn.join('\n'), /the week ended 2026-10-09 reads 5\.50% in \w+ and 5\.25% in \w+/);
  }));

test('an unreadable download is kept aside and recorded nowhere', () =>
  withTempDir(async (dir) => {
    const page = path.join(dir, 'page.xlsx');
    await writeFile(page, '<html>418</html>');

    await assert.rejects(run(dir, { download: downloading(page) }), /cannot be read, and is kept in .*\.last-failure/);
    assert.deepEqual((await readdir(path.join(dir, 'out'))).sort(), [FAILURE]);
  }));

test('a refused visit writes nothing and leaves no download folder', () =>
  withTempDir(async (dir) => {
    const refused = async ({ dir: downloads }) => {
      await mkdir(downloads, { recursive: true });
      throw new Error('refused at the page, and will not retry: the site answered HTTP 418');
    };

    await assert.rejects(run(dir, { download: refused }), /HTTP 418/);
    assert.deepEqual(await readdir(path.join(dir, 'out')).catch(() => []), []);
  }));

test("the day is India's", () => {
  assert.equal(dateInIndia(new Date('2026-12-11T19:00:00Z')), '2026-12-12');
  assert.equal(dateInIndia(new Date('2026-12-11T18:00:00Z')), '2026-12-11');
});
