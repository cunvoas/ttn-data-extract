<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import AirQualityChart from './components/AirQualityChart.vue';
import ThresholdSummary from './components/ThresholdSummary.vue';
import type {
  AppConfig,
  BucketKey,
  DataPoint,
  DataSourceMode,
  IndexManifest,
  PeriodKind,
  PollutantKey,
  ZoomRange,
} from './types';

// Mapping entre onglets de période, pas d'agrégation API et fenêtre par défaut (en jours).
const PERIOD_TABS: { key: PeriodKind; label: string; bucket: BucketKey; days: number }[] = [
  { key: 'week', label: 'Semaine (30 min)', bucket: '30m', days: 7 },
  { key: 'month', label: 'Mois (1 h)', bucket: '1h', days: 30 },
  { key: 'quarter', label: 'Trimestre (6 h)', bucket: '6h', days: 90 },
  { key: 'year', label: 'Année (Jour)', bucket: '1d', days: 365 },
];

const config = ref<AppConfig | null>(null);
const activeMode = ref<DataSourceMode>('static');
const manifest = ref<IndexManifest | null>(null);

const selectedPollutant = ref<PollutantKey>('pm25');
const selectedPeriod = ref<PeriodKind>('week');
const selectedFileId = ref<string>('');

// API custom date range state
const apiCustomRange = ref(false);
const apiFromDate = ref('');
const apiToDate = ref('');
const apiBucket = ref<BucketKey>('30m');

const points = ref<DataPoint[]>([]);
const zoomRange = ref<ZoomRange>({ startPercent: 0, endPercent: 100 });
const loading = ref(true);
const errorMessage = ref<string | null>(null);

// Cache mémoire par clé (`static:<fichier>` ou `api:<url>`) pour éviter de re-télécharger les périodes déjà vues.
const dataCache = new Map<string, DataPoint[]>();

const pollutantKeys = computed<PollutantKey[]>(() =>
  config.value ? (Object.keys(config.value.pollutants) as PollutantKey[]) : [],
);

const currentPollutant = computed(() =>
  config.value ? config.value.pollutants[selectedPollutant.value] : null,
);

const canToggleApi = computed(() => Boolean(config.value?.dataSource.apiBaseUrl?.trim()));

const availableFiles = computed(() => manifest.value?.periods[selectedPeriod.value] ?? []);

// Découpe les points sur la fenêtre actuellement zoomée afin de recalculer la synthèse OMS en temps réel.
const visiblePoints = computed(() => {
  if (points.value.length === 0) return [];
  const startIdx = Math.floor((zoomRange.value.startPercent / 100) * points.value.length);
  const endIdx = Math.ceil((zoomRange.value.endPercent / 100) * points.value.length);
  return points.value.slice(startIdx, Math.max(startIdx + 1, endIdx));
});

// Construit une URL relative (`./...`) ou absolue selon la présence de `staticBaseUrl`.
function joinBase(base: string, relPath: string): string {
  const cleanRel = relPath.replace(/^\/+/, '');
  const trimmed = base.trim().replace(/\/+$/, '');
  return trimmed ? `${trimmed}/${cleanRel}` : `./${cleanRel}`;
}

function toDateInput(d: Date): string {
  return d.toISOString().slice(0, 10);
}

function applyPresetDatesForPeriod(period: PeriodKind) {
  const tab = PERIOD_TABS.find((t) => t.key === period) ?? PERIOD_TABS[0];
  const now = new Date();
  const from = new Date(now.getTime() - tab.days * 86_400_000);
  apiFromDate.value = toDateInput(from);
  apiToDate.value = toDateInput(now);
  apiBucket.value = tab.bucket;
}

async function fetchJsonCached(cacheKey: string, url: string): Promise<void> {
  const cached = dataCache.get(cacheKey);
  if (cached) {
    points.value = cached;
    zoomRange.value = { startPercent: 0, endPercent: 100 };
    errorMessage.value = null;
    return;
  }

  loading.value = true;
  errorMessage.value = null;
  try {
    const response = await fetch(url);
    if (!response.ok) {
      throw new Error(`Erreur HTTP ${response.status} sur ${url}`);
    }
    const parsed = (await response.json()) as DataPoint[];
    dataCache.set(cacheKey, parsed);
    points.value = parsed;
    zoomRange.value = { startPercent: 0, endPercent: 100 };
  } catch (err) {
    errorMessage.value = err instanceof Error ? err.message : 'Erreur de chargement des données';
  } finally {
    loading.value = false;
  }
}

async function loadStaticIndex(): Promise<void> {
  if (!config.value || manifest.value) return;
  const url = joinBase(config.value.dataSource.staticBaseUrl, 'data/index.json');
  const response = await fetch(url, { cache: 'no-cache' });
  if (!response.ok) {
    throw new Error(`Impossible de charger ${url} (HTTP ${response.status})`);
  }
  manifest.value = (await response.json()) as IndexManifest;
}

async function loadSelectedStaticFile(): Promise<void> {
  if (!config.value) return;
  const entry = availableFiles.value.find((e) => e.id === selectedFileId.value);
  if (!entry) {
    points.value = [];
    loading.value = false;
    return;
  }
  const url = joinBase(config.value.dataSource.staticBaseUrl, entry.file);
  await fetchJsonCached(`static:${entry.file}`, url);
}

async function loadApiSeries(): Promise<void> {
  if (!config.value) return;
  const { apiBaseUrl, deviceId } = config.value.dataSource;
  if (!apiBaseUrl || !deviceId) {
    errorMessage.value = 'apiBaseUrl et deviceId doivent être renseignés dans config.json';
    return;
  }

  const fromIso = `${apiFromDate.value}T00:00:00Z`;
  const toIso = `${apiToDate.value}T23:59:59Z`;
  const params = new URLSearchParams({
    from: fromIso,
    to: toIso,
    bucket: apiBucket.value,
  });
  const base = apiBaseUrl.trim().replace(/\/+$/, '');
  const url = `${base}/api/devices/${encodeURIComponent(deviceId)}/series?${params.toString()}`;
  await fetchJsonCached(`api:${url}`, url);
}

async function syncStaticPeriodSelection() {
  const list = availableFiles.value;
  selectedFileId.value = list[0]?.id ?? '';
  await loadSelectedStaticFile();
}

watch(selectedPeriod, async (period) => {
  if (activeMode.value === 'static') {
    await syncStaticPeriodSelection();
  } else {
    apiCustomRange.value = false;
    applyPresetDatesForPeriod(period);
    await loadApiSeries();
  }
});

watch(selectedFileId, () => {
  if (activeMode.value === 'static' && selectedFileId.value) {
    void loadSelectedStaticFile();
  }
});

watch(activeMode, async (mode) => {
  errorMessage.value = null;
  if (mode === 'static') {
    try {
      await loadStaticIndex();
      await syncStaticPeriodSelection();
    } catch (err) {
      errorMessage.value = err instanceof Error ? err.message : 'Erreur chargement index.json';
    }
  } else {
    applyPresetDatesForPeriod(selectedPeriod.value);
    await loadApiSeries();
  }
});

onMounted(async () => {
  try {
    const response = await fetch('./config.json');
    if (!response.ok) {
      throw new Error(`Impossible de charger config.json (HTTP ${response.status})`);
    }
    config.value = (await response.json()) as AppConfig;
    activeMode.value = config.value.dataSource.mode;

    if (activeMode.value === 'static') {
      await loadStaticIndex();
      await syncStaticPeriodSelection();
    } else {
      applyPresetDatesForPeriod(selectedPeriod.value);
      await loadApiSeries();
    }
  } catch (err) {
    errorMessage.value = err instanceof Error ? err.message : 'Erreur de chargement config.json';
    loading.value = false;
  }
});
</script>

<template>
  <div class="mx-auto max-w-6xl px-4 py-6 sm:px-6 lg:px-8">
    <header
      v-if="config"
      class="mb-6 space-y-4 rounded-xl border border-slate-200 bg-white p-5 shadow-sm"
    >
      <div class="flex flex-col gap-3 md:flex-row md:items-center md:justify-between">
        <div>
          <h1 class="text-2xl font-bold tracking-tight text-slate-900">
            {{ config.stationName }}
          </h1>
          <p class="mt-1 text-sm text-slate-500">{{ config.sourceAttribution }}</p>
        </div>

        <div class="flex flex-wrap items-center gap-3">
          <!-- Onglets par polluant -->
          <div class="inline-flex rounded-lg bg-slate-100 p-1" role="tablist">
            <button
              v-for="key in pollutantKeys"
              :key="key"
              type="button"
              role="tab"
              :aria-selected="selectedPollutant === key"
              class="rounded-md px-3.5 py-1.5 text-sm font-medium transition"
              :class="
                selectedPollutant === key
                  ? 'bg-[#1e3a8a] text-white shadow-sm'
                  : 'text-slate-600 hover:text-slate-900'
              "
              @click="selectedPollutant = key"
            >
              {{ config.pollutants[key].label }}
            </button>
          </div>

          <!-- Sélecteur de mode Static / API -->
          <div v-if="canToggleApi" class="inline-flex rounded-lg bg-slate-100 p-1">
            <button
              type="button"
              class="rounded-md px-3 py-1.5 text-xs font-semibold uppercase tracking-wide transition"
              :class="
                activeMode === 'static'
                  ? 'bg-white text-slate-900 shadow-sm'
                  : 'text-slate-600 hover:text-slate-900'
              "
              @click="activeMode = 'static'"
            >
              JSON statique
            </button>
            <button
              type="button"
              class="rounded-md px-3 py-1.5 text-xs font-semibold uppercase tracking-wide transition"
              :class="
                activeMode === 'api'
                  ? 'bg-white text-slate-900 shadow-sm'
                  : 'text-slate-600 hover:text-slate-900'
              "
              @click="activeMode = 'api'"
            >
              API live
            </button>
          </div>
        </div>
      </div>

      <!-- Barre de sélection de période / fichier -->
      <div class="flex flex-wrap items-center justify-between gap-3 border-t border-slate-100 pt-4">
        <div class="inline-flex flex-wrap rounded-lg bg-slate-100 p-1">
          <button
            v-for="tab in PERIOD_TABS"
            :key="tab.key"
            type="button"
            class="rounded-md px-3 py-1.5 text-sm font-medium transition"
            :class="
              selectedPeriod === tab.key && !apiCustomRange
                ? 'bg-white text-slate-900 shadow-sm'
                : 'text-slate-600 hover:text-slate-900'
            "
            @click="
              apiCustomRange = false;
              selectedPeriod = tab.key;
            "
          >
            {{ tab.label }}
          </button>
        </div>

        <!-- Mode statique : sélecteur de fichier précis -->
        <div v-if="activeMode === 'static'" class="flex items-center gap-2">
          <label for="period-file-select" class="text-xs font-medium text-slate-500">
            Période :
          </label>
          <select
            id="period-file-select"
            v-model="selectedFileId"
            class="rounded-lg border border-slate-300 bg-white px-3 py-1.5 text-sm font-medium text-slate-800 shadow-sm focus:border-[#1e3a8a] focus:outline-none"
          >
            <option v-for="entry in availableFiles" :key="entry.id" :value="entry.id">
              {{ entry.label }}
            </option>
          </select>
        </div>

        <!-- Mode API : plage libre de date à date -->
        <form
          v-else
          class="flex flex-wrap items-center gap-2 text-sm"
          @submit.prevent="
            apiCustomRange = true;
            loadApiSeries();
          "
        >
          <input
            v-model="apiFromDate"
            type="date"
            aria-label="Date de début"
            class="rounded-lg border border-slate-300 px-2.5 py-1 text-slate-800"
          />
          <span class="text-slate-400">→</span>
          <input
            v-model="apiToDate"
            type="date"
            aria-label="Date de fin"
            class="rounded-lg border border-slate-300 px-2.5 py-1 text-slate-800"
          />
          <select
            v-model="apiBucket"
            aria-label="Pas d'agrégation"
            class="rounded-lg border border-slate-300 bg-white px-2.5 py-1 text-slate-800"
          >
            <option value="30m">30 min</option>
            <option value="1h">1 heure</option>
            <option value="6h">6 heures</option>
            <option value="1d">Jour</option>
          </select>
          <button
            type="submit"
            class="rounded-lg bg-[#1e3a8a] px-3 py-1.5 text-xs font-semibold text-white hover:bg-blue-900"
          >
            Charger
          </button>
        </form>
      </div>
    </header>

    <div
      v-if="errorMessage"
      class="rounded-xl border border-red-200 bg-red-50 p-4 text-sm text-red-700"
    >
      {{ errorMessage }}
    </div>

    <div
      v-else-if="loading && !currentPollutant"
      class="rounded-xl border border-slate-200 bg-white p-12 text-center text-sm text-slate-500"
    >
      Chargement des données...
    </div>

    <main v-else-if="config && currentPollutant" class="space-y-4">
      <AirQualityChart
        :points="points"
        :pollutant-key="selectedPollutant"
        :pollutant="currentPollutant"
        :station-name="config.stationName"
        @zoom-change="zoomRange = $event"
      />

      <ThresholdSummary
        :points="visiblePoints"
        :pollutant-key="selectedPollutant"
        :pollutant="currentPollutant"
      />
    </main>
  </div>
</template>
