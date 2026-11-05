import { fetchDay } from './day.mjs';
import { downloadReports } from './download.mjs';
import { parseOptions } from './options.mjs';

const log = (line) => console.log(`span-fetch: ${line}`);

async function main() {
  const { date, out, zip, headed, slowMo } = parseOptions(process.argv.slice(2));
  const download = (request) => downloadReports({ ...request, headed, slowMo, log });
  const run = await fetchDay({ date, out, zip, download, log });
  if (run.failure) throw new Error(run.failure);
}

main().catch((error) => {
  console.error(`span-fetch: ${error.message}`);
  process.exitCode = 1;
});
