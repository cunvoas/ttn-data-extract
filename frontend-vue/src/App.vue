<script setup lang="ts">
import { computed, onMounted, ref, watch } from 'vue';
import AirQualityChart from './components/AirQualityChart.vue';
import ThresholdSummary from './components/ThresholdSummary.vue';
import type { AppConfig, DataPoint, PollutantKey, ResolutionKey, ZoomRange } from './types';

const config = ref<AppConfig | null>(null);
const selectedPollutant = ref<PollutantKey>('pm25');
const selectedResolution = ref<ResolutionKey>('30min');
const points = ref<DataPoint[]>([]);
const zoomRange = ref<ZoomRange>({ startPercent: 0, endPercent: 100 });
const loading = ref(true);
const errorMessage = ref<string | null>(null);

const dataCache = new Map<ResolutionKey, DataPoint[]>();

const pollutantKeys = computed<PollutantKey[]>(() =>
  config.value ? (Object.keys(config.value.pollutants) as PollutantKey[]) : [],
);

const resolutionKeys = computed<ResolutionKey[]>(() =>
  config.value ? (Object.keys(config.value.resolutions) as ResolutionKey[]) : [],
);

const currentPollutant = computed(() =>
  config.value ? config.value.pollutants[selectedPollutant.value] : null,
);

const visiblePoints = computed(() => {
  if (points.value.length === 0) return [];
  const startIdx = Math.floor((zoomRange.value.startPercent / 100) * points.value.length);
  const endIdx = Math.ceil((zoomRange.value.endPercent / 100) * points.value.length);
  return points.value.slice(startIdx, Math.max(startIdx + 1, endIdx));
});

async function loadResolution(resolution: ResolutionKey) {
  if (!config.value) return;

  const cached = dataCache.get(resolution);
  if (cached) {
    points.value = cached;
    zoomRange.value = { startPercent: 0, endPercent: 100 };
    return;
  }

  loading.value = true;
  errorMessage.value = null;
  try {
    const file = config.value.resolutions[resolution].file;
    const response = await fetch(`./${file}`);
    if (!response.ok) {
      throw new Error(`Impossible de charger ${file} (HTTP ${response.status})`);
    }
    const parsed = (await response.json()) as DataPoint[];
    dataCache.set(resolution, parsed);
    points.value = parsed;
    zoomRange.value = { startPercent: 0, endPercent: 100 };
  } catch (err) {
    errorMessage.value = err instanceof Error ? err.message : 'Erreur de chargement des données';
  } finally {
    loading.value = false;
  }
}

watch(selectedResolution, (res) => {
  void loadResolution(res);
});

onMounted(async () => {
  try {
    const response = await fetch('./config.json');
    if (!response.ok) {
      throw new Error(`Impossible de charger config.json (HTTP ${response.status})`);
    }
    config.value = (await response.json()) as AppConfig;
    await loadResolution(selectedResolution.value);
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
      class="mb-6 flex flex-col gap-4 rounded-xl border border-slate-200 bg-white p-5 shadow-sm md:flex-row md:items-center md:justify-between"
    >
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

        <!-- Sélecteur de résolution temporelle -->
        <div class="inline-flex rounded-lg bg-slate-100 p-1">
          <button
            v-for="key in resolutionKeys"
            :key="key"
            type="button"
            class="rounded-md px-3 py-1.5 text-sm font-medium transition"
            :class="
              selectedResolution === key
                ? 'bg-white text-slate-900 shadow-sm'
                : 'text-slate-600 hover:text-slate-900'
            "
            @click="selectedResolution = key"
          >
            {{ config.resolutions[key].label }}
          </button>
        </div>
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
