export type PollutantKey = 'pm25' | 'pm10';
export type ResolutionKey = '30min' | 'daily' | 'weekly';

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

export interface ResolutionConfig {
  label: string;
  description: string;
  file: string;
}

export interface AppConfig {
  stationName: string;
  sourceAttribution: string;
  pollutants: Record<PollutantKey, PollutantConfig>;
  resolutions: Record<ResolutionKey, ResolutionConfig>;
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
