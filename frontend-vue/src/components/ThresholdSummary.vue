<script setup lang="ts">
import { computed } from 'vue';
import type { DataPoint, PollutantConfig, PollutantKey } from '../types';

const props = defineProps<{
  points: DataPoint[];
  pollutantKey: PollutantKey;
  pollutant: PollutantConfig;
}>();

const dateFormatter = new Intl.DateTimeFormat('fr-FR', {
  dateStyle: 'medium',
  timeStyle: 'short',
});

// Calcule moyenne, pic maximal et dépassements des seuils OMS sur les points visibles (zoom inclus).
const stats = computed(() => {
  const valid = props.points
    .map((p) => ({ t: p.t, value: p[props.pollutantKey] }))
    .filter((item): item is { t: string; value: number } => item.value !== null);

  if (valid.length === 0) {
    return null;
  }

  let sum = 0;
  let peak = valid[0];
  for (const item of valid) {
    sum += item.value;
    if (item.value > peak.value) {
      peak = item;
    }
  }

  const exceedances = props.pollutant.thresholds.map((threshold) => {
    const count = valid.filter((item) => item.value > threshold.value).length;
    const pct = (count / valid.length) * 100;
    return {
      threshold,
      count,
      pct,
    };
  });

  return {
    total: valid.length,
    average: sum / valid.length,
    peakValue: peak.value,
    peakDate: dateFormatter.format(new Date(peak.t)),
    exceedances,
  };
});
</script>

<template>
  <div class="grid gap-4 lg:grid-cols-2">
    <!-- Encart pédagogique OMS -->
    <section class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
      <h2 class="text-sm font-semibold uppercase tracking-wide text-slate-500">
        Repères OMS — {{ pollutant.label }}
      </h2>
      <ul class="mt-3 space-y-3">
        <li
          v-for="threshold in pollutant.thresholds"
          :key="threshold.label"
          class="flex items-start gap-3 text-sm text-slate-700"
        >
          <span
            class="mt-1.5 h-2.5 w-2.5 shrink-0 rounded-full"
            :style="{ backgroundColor: threshold.color }"
          />
          <div>
            <p class="font-semibold text-slate-900">
              {{ threshold.label }} : {{ threshold.value }} {{ pollutant.unit }}
            </p>
            <p class="text-slate-600">{{ threshold.description }}</p>
          </div>
        </li>
      </ul>
    </section>

    <!-- Tableau récapitulatif dynamique sur la période affichée -->
    <section class="rounded-xl border border-slate-200 bg-white p-5 shadow-sm">
      <h2 class="text-sm font-semibold uppercase tracking-wide text-slate-500">
        Synthèse sur la période affichée
      </h2>

      <p v-if="!stats" class="mt-3 text-sm text-slate-500">
        Aucune mesure disponible sur cette fenêtre temporelle.
      </p>

      <table v-else class="mt-3 w-full text-left text-sm">
        <tbody class="divide-y divide-slate-100">
          <tr>
            <th class="py-2 font-medium text-slate-600">Mesures analysées</th>
            <td class="py-2 text-right font-semibold text-slate-900">{{ stats.total }}</td>
          </tr>
          <tr>
            <th class="py-2 font-medium text-slate-600">Moyenne</th>
            <td class="py-2 text-right font-semibold text-slate-900">
              {{ stats.average.toFixed(1) }} {{ pollutant.unit }}
            </td>
          </tr>
          <tr>
            <th class="py-2 font-medium text-slate-600">Pic maximal</th>
            <td class="py-2 text-right font-semibold text-slate-900">
              {{ stats.peakValue.toFixed(1) }} {{ pollutant.unit }}
              <span class="block text-xs font-normal text-slate-500">{{ stats.peakDate }}</span>
            </td>
          </tr>
          <tr v-for="item in stats.exceedances" :key="item.threshold.label">
            <th class="py-2 font-medium text-slate-600">
              Dépassements {{ item.threshold.label }} (&gt; {{ item.threshold.value }}
              {{ pollutant.unit }})
            </th>
            <td class="py-2 text-right font-semibold" :style="{ color: item.threshold.color }">
              {{ item.count }} ({{ item.pct.toFixed(1) }} %)
            </td>
          </tr>
        </tbody>
      </table>
    </section>
  </div>
</template>
