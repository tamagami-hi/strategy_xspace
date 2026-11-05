const IST_TIME_ZONE = 'Asia/Kolkata';
const SPAN_KINDS = ['i1', 'i2', 'i3', 'i4', 'i5', 's'];

export const FORM = { asPublished: 'asPublished', zstd: 'zstd', spanZip: 'spanZip' };

export function isCalendarDate(value) {
  const match = /^(\d{4})-(\d{2})-(\d{2})$/.exec(value);
  if (!match) return false;
  const [year, month, day] = match.slice(1).map(Number);
  const parsed = new Date(Date.UTC(year, month - 1, day));
  return parsed.getUTCMonth() === month - 1 && parsed.getUTCDate() === day;
}

export function todayInIst(now = new Date()) {
  return new Intl.DateTimeFormat('en-CA', { timeZone: IST_TIME_ZONE }).format(now);
}

const exactly = (label, published, form = FORM.asPublished) => ({
  label,
  form,
  matches: (name) => name === published,
  storedName: (name) => (form === FORM.zstd ? `${name}.zst` : name),
});

const spanReport = (compactDate, kind) => ({
  ...exactly(`nsccl.${compactDate}.${kind}`, `nsccl.${compactDate}.${kind}.zip`, FORM.spanZip),
  storedName: () => `nsccl.${compactDate}.${kind}.spn.zst`,
});

const bhavcopyReport = (compactDate) => {
  const pattern = new RegExp(`^BhavCopy_NSE_FO_\\d+_\\d+_\\d+_${compactDate}_F_\\d+\\.csv\\.zip$`);
  return {
    label: 'BhavCopy_NSE_FO',
    form: FORM.asPublished,
    matches: (name) => pattern.test(name),
    storedName: (name) => name,
  };
};

export function requiredReports(date) {
  const [year, month, day] = date.split('-');
  const compactDate = `${year}${month}${day}`;
  const indianDate = `${day}${month}${year}`;
  const reports = [
    ...SPAN_KINDS.map((kind) => spanReport(compactDate, kind)),
    exactly('F_AEL_OPT_CONTRACTS', `F_AEL_OPT_CONTRACTS_${indianDate}.csv.gz`),
    exactly('ael', `ael_${indianDate}.csv`),
    exactly('NSE_FO_contract', `NSE_FO_contract_${indianDate}.csv.gz`),
    bhavcopyReport(compactDate),
    exactly('Contract_Delta', `Contract_Delta_${indianDate}.csv`, FORM.zstd),
    exactly('FOSett_prce', `FOSett_prce_${indianDate}.csv`),
    exactly('FOVOLT', `FOVOLT_${indianDate}.csv`),
    exactly('fo_secban', `fo_secban_${indianDate}.csv`),
  ];
  return reports.map((report) => ({ ...report, date }));
}
