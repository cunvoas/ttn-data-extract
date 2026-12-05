/** Contrats TypeScript partagés entre config.json, les JSON statiques/API et les composants Vue. */

export type PollutantKey = 'pm25' | 'pm10';
export type PeriodKind = 'week' | 'month' | 'quarter' | 'year';
export type DataSourceMode = 'static' | 'api';
export type BucketKey = '30m' | '1h' | '6h' | '1d';

export interface ThresholdConfig {
  label: string;
  value: number;
  color: string;
  lineStyle: 'solid' | 'dashed' | 'dotted';
  description: string;
}

export interface PollutantConfig {
  label: string;
  unit: string;
  color: string;
  thresholds: ThresholdConfig[];
}

export interface DataSourceConfig {
  mode: DataSourceMode;
  staticBaseUrl: string;
  apiBaseUrl: string;
  deviceId: string;
}

export interface AppConfig {
  stationName: string;
  sourceAttribution: string;
  dataSource: DataSourceConfig;
  pollutants: Record<PollutantKey, PollutantConfig>;
}

export interface PeriodEntry {
  id: string;
  label: string;
  file: string;
}

export interface IndexManifest {
  generatedAt: string;
  deviceId?: string;
  periods: Record<PeriodKind, PeriodEntry[]>;
}

export interface DataPoint {
  t: string;
  pm25: number | null;
  pm10: number | null;
}

export interface ZoomRange {
  startPercent: number;
  endPercent: number;
}
