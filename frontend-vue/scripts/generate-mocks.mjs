import { mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = dirname(fileURLToPath(import.meta.url));
const outDir = resolve(__dirname, '../public/data');

// Remove legacy flat files if present.
for (const legacy of ['30min.json', 'daily.json', 'weekly.json']) {
  rmSync(resolve(outDir, legacy), { force: true });
}

for (const sub of ['week', 'month', 'quarter', 'year']) {
  mkdirSync(resolve(outDir, sub), { recursive: true });
}

function mulberry32(seed) {
  let a = seed >>> 0;
  return () => {
    a |= 0;
    a = (a + 0x6d2b79f5) | 0;
    let t = Math.imul(a ^ (a >>> 15), 1 | a);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

const rand = mulberry32(20261205);
const round1 = (v) => Math.round(v * 10) / 10;

function generateRange(startMs, endMs, stepMs, { diurnal = false, seasonal = false } = {}) {
  const points = [];
  for (let ms = startMs; ms < endMs; ms += stepMs) {
    const ts = new Date(ms);
    const hour = ts.getUTCHours() + ts.getUTCMinutes() / 60;
    const dayOfYear = Math.floor(
      (ms - Date.UTC(ts.getUTCFullYear(), 0, 1)) / 86_400_000,
    );

    const diurnalWave = diurnal
      ? Math.sin(((hour - 7) / 24) * 2 * Math.PI) * 3.5 +
        Math.sin(((hour - 19) / 12) * 2 * Math.PI) * 2.0
      : 0;
    const seasonalWave = seasonal
      ? Math.cos((dayOfYear / 365) * 2 * Math.PI) * 5.2
      : 0;
    const spike = rand() > 0.92 ? 7 + rand() * 13 : 0;
    const noise = (rand() - 0.5) * 3.0;

    const pm25 = Math.max(2.2, 10.5 + diurnalWave + seasonalWave + spike + noise);
    const pm10 = Math.max(
      pm25 + 2.0,
      19.5 + diurnalWave * 1.4 + seasonalWave * 1.6 + spike * 1.7 + noise * 1.4,
    );

    points.push({
      t: ts.toISOString().replace(/\.\d{3}Z$/, 'Z'),
      pm25: round1(pm25),
      pm10: round1(pm10),
    });
  }
  return points;
}

const HOUR = 60 * 60 * 1000;
const DAY = 24 * HOUR;

// 1. Weeks (30-min buckets): 2026-W46 .. 2026-W49
const weeks = [
  { id: '2026-W49', label: 'Semaine 49 (2026)', start: Date.UTC(2026, 10, 30), end: Date.UTC(2026, 11, 5, 22) },
  { id: '2026-W48', label: 'Semaine 48 (2026)', start: Date.UTC(2026, 10, 23), end: Date.UTC(2026, 10, 30) },
  { id: '2026-W47', label: 'Semaine 47 (2026)', start: Date.UTC(2026, 10, 16), end: Date.UTC(2026, 10, 23) },
  { id: '2026-W46', label: 'Semaine 46 (2026)', start: Date.UTC(2026, 10, 9), end: Date.UTC(2026, 10, 16) },
];
for (const w of weeks) {
  const data = generateRange(w.start, w.end, 30 * 60 * 1000, { diurnal: true });
  writeFileSync(resolve(outDir, 'week', `${w.id}.json`), JSON.stringify(data));
}

// 2. Months (1-hour buckets): 2026-09 .. 2026-12
const months = [
  { id: '2026-12', label: 'Décembre 2026', start: Date.UTC(2026, 11, 1), end: Date.UTC(2026, 11, 5, 22) },
  { id: '2026-11', label: 'Novembre 2026', start: Date.UTC(2026, 10, 1), end: Date.UTC(2026, 11, 1) },
  { id: '2026-10', label: 'Octobre 2026', start: Date.UTC(2026, 9, 1), end: Date.UTC(2026, 10, 1) },
  { id: '2026-09', label: 'Septembre 2026', start: Date.UTC(2026, 8, 1), end: Date.UTC(2026, 9, 1) },
];
for (const m of months) {
  const data = generateRange(m.start, m.end, HOUR, { diurnal: true, seasonal: true });
  writeFileSync(resolve(outDir, 'month', `${m.id}.json`), JSON.stringify(data));
}

// 3. Quarters (6-hour buckets): 2026-Q1 .. 2026-Q4
const quarters = [
  { id: '2026-Q4', label: 'T4 2026 (Oct–Déc)', start: Date.UTC(2026, 9, 1), end: Date.UTC(2026, 11, 5, 22) },
  { id: '2026-Q3', label: 'T3 2026 (Juil–Sep)', start: Date.UTC(2026, 6, 1), end: Date.UTC(2026, 9, 1) },
  { id: '2026-Q2', label: 'T2 2026 (Avr–Juin)', start: Date.UTC(2026, 3, 1), end: Date.UTC(2026, 6, 1) },
  { id: '2026-Q1', label: 'T1 2026 (Jan–Mar)', start: Date.UTC(2026, 0, 1), end: Date.UTC(2026, 3, 1) },
];
for (const q of quarters) {
  const data = generateRange(q.start, q.end, 6 * HOUR, { seasonal: true });
  writeFileSync(resolve(outDir, 'quarter', `${q.id}.json`), JSON.stringify(data));
}

// 4. Years (daily buckets): 2025, 2026
const years = [
  { id: '2026', label: 'Année 2026', start: Date.UTC(2026, 0, 1), end: Date.UTC(2026, 11, 6) },
  { id: '2025', label: 'Année 2025', start: Date.UTC(2025, 0, 1), end: Date.UTC(2026, 0, 1) },
];
for (const y of years) {
  const data = generateRange(y.start, y.end, DAY, { seasonal: true });
  writeFileSync(resolve(outDir, 'year', `${y.id}.json`), JSON.stringify(data));
}

const manifest = {
  generatedAt: '2026-12-05T22:00:00Z',
  deviceId: 'v2-arduino-sensor',
  periods: {
    week: weeks.map((w) => ({ id: w.id, label: w.label, file: `data/week/${w.id}.json` })),
    month: months.map((m) => ({ id: m.id, label: m.label, file: `data/month/${m.id}.json` })),
    quarter: quarters.map((q) => ({ id: q.id, label: q.label, file: `data/quarter/${q.id}.json` })),
    year: years.map((y) => ({ id: y.id, label: y.label, file: `data/year/${y.id}.json` })),
  },
};

writeFileSync(resolve(outDir, 'index.json'), JSON.stringify(manifest, null, 2));
console.log(`Generated partitioned mocks + index.json in ${outDir}`);
