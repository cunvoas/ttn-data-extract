import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = dirname(fileURLToPath(import.meta.url));
const outDir = resolve(__dirname, '../public/data');
mkdirSync(outDir, { recursive: true });

// Deterministic PRNG so mock datasets are reproducible across runs.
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

function generateSeries({ count, stepMs, startMs, basePm25, basePm10, diurnal, seasonal }) {
  const points = [];
  for (let i = 0; i < count; i += 1) {
    const ts = new Date(startMs + i * stepMs);
    const hour = ts.getUTCHours() + ts.getUTCMinutes() / 60;
    const dayOfYear = Math.floor(
      (ts.getTime() - Date.UTC(ts.getUTCFullYear(), 0, 1)) / 86_400_000,
    );

    const diurnalWave = diurnal
      ? Math.sin(((hour - 7) / 24) * 2 * Math.PI) * 3.5 +
        Math.sin(((hour - 19) / 12) * 2 * Math.PI) * 2.2
      : 0;

    // Higher particulate levels in winter (heating + inversion).
    const seasonalWave = seasonal
      ? Math.cos((dayOfYear / 365) * 2 * Math.PI) * 5.5
      : 0;

    const spike = rand() > 0.9 ? 8 + rand() * 14 : 0;
    const noise = (rand() - 0.5) * 3.2;

    const pm25 = Math.max(2.1, basePm25 + diurnalWave + seasonalWave + spike + noise);
    const pm10 = Math.max(
      pm25 + 2.0,
      basePm10 + diurnalWave * 1.4 + seasonalWave * 1.6 + spike * 1.8 + noise * 1.5,
    );

    points.push({
      t: ts.toISOString().replace(/\.\d{3}Z$/, 'Z'),
      pm25: round1(pm25),
      pm10: round1(pm10),
    });
  }
  return points;
}

const now = Date.UTC(2026, 11, 5, 12, 0, 0);

const data30min = generateSeries({
  count: 96,
  stepMs: 30 * 60 * 1000,
  startMs: now - 48 * 60 * 60 * 1000,
  basePm25: 10.5,
  basePm10: 19.5,
  diurnal: true,
  seasonal: false,
});

const dataDaily = generateSeries({
  count: 365,
  stepMs: 24 * 60 * 60 * 1000,
  startMs: now - 365 * 24 * 60 * 60 * 1000,
  basePm25: 11.0,
  basePm10: 21.0,
  diurnal: false,
  seasonal: true,
});

const dataWeekly = generateSeries({
  count: 104,
  stepMs: 7 * 24 * 60 * 60 * 1000,
  startMs: now - 104 * 7 * 24 * 60 * 60 * 1000,
  basePm25: 10.8,
  basePm10: 20.5,
  diurnal: false,
  seasonal: true,
});

writeFileSync(resolve(outDir, '30min.json'), JSON.stringify(data30min));
writeFileSync(resolve(outDir, 'daily.json'), JSON.stringify(dataDaily));
writeFileSync(resolve(outDir, 'weekly.json'), JSON.stringify(dataWeekly));

console.log(
  `Generated mock files in ${outDir}: 30min (${data30min.length}), daily (${dataDaily.length}), weekly (${dataWeekly.length})`,
);
