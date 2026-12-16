export type FilterType =
  | "low_shelf"
  | "peaking"
  | "high_shelf"
  | "high_pass"
  | "low_pass";

export interface EqBandConfig {
  id: number;
  enabled: boolean;
  filter_type: FilterType;
  freq_hz: number;
  gain_db: number;
  q: number;
}

export interface EqConfig {
  enabled: boolean;
  preamp_db: number;
  bands: EqBandConfig[];
}

export interface EqPreset {
  id: string;
  name: string;
  description: string;
  config: EqConfig;
}

export interface ProfileDspParams {
  volume: number;
  muted: boolean;
  eq: EqConfig;
}

export interface ProfileConfig {
  id: string;
  name: string;
  color: string;
  target_device_id: string | null;
  dsp: ProfileDspParams;
  active_preset_id: string | null;
}

export interface AudioDevice {
  id: string;
  name: string;
  is_default: boolean;
  is_virtual_candidate: boolean;
}

export interface AudioApp {
  app_id: string;
  display_name: string;
  exe_path: string | null;
  pids: number[];
  is_playing: boolean;
  current_device_id: string | null;
}

export interface RoutingRule {
  app_id: string;
  display_name: string;
  profile_id: string;
}

export interface MeterSnapshot {
  peak_l: number;
  peak_r: number;
  rms_l: number;
  rms_r: number;
  clipped: boolean;
}

export interface ProfileMeterUpdate {
  profile_id: string;
  meter: MeterSnapshot;
}

export interface EngineStatus {
  running: boolean;
  virtual_sink_id: string | null;
  virtual_sink_name: string | null;
  active_captures: number;
  active_renders: number;
  sample_rate: number;
  last_error: string | null;
}

export interface AppConfig {
  virtual_sink_id: string | null;
  minimize_to_tray: boolean;
  auto_start_engine: boolean;
  profiles: ProfileConfig[];
  rules: RoutingRule[];
  custom_presets: EqPreset[];
}

export interface FullStatePayload {
  config: AppConfig;
  devices: AudioDevice[];
  apps: AudioApp[];
  status: EngineStatus;
  builtin_presets: EqPreset[];
}
