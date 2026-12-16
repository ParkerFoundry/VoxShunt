import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import type {
  AppConfig,
  AudioApp,
  AudioDevice,
  EngineStatus,
  EqConfig,
  FullStatePayload,
  ProfileDspParams,
  ProfileMeterUpdate,
} from "../types/audio";

export interface EnvironmentSnapshot {
  devices: AudioDevice[];
  apps: AudioApp[];
  status: EngineStatus;
}

export const isTauriEnv = (): boolean =>
  typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;

export async function getFullState(): Promise<FullStatePayload> {
  return invoke<FullStatePayload>("get_full_state");
}

export async function refreshAudioEnvironment(): Promise<EnvironmentSnapshot> {
  return invoke<EnvironmentSnapshot>("refresh_audio_environment");
}

export async function setEngineRunning(running: boolean): Promise<EngineStatus> {
  return invoke<EngineStatus>("set_engine_running", { running });
}

export async function setVirtualSink(
  deviceId: string | null
): Promise<FullStatePayload> {
  return invoke<FullStatePayload>("set_virtual_sink", { deviceId });
}

export async function updateSettings(
  minimizeToTray: boolean,
  autoStartEngine: boolean
): Promise<AppConfig> {
  return invoke<AppConfig>("update_settings", {
    minimizeToTray,
    autoStartEngine,
  });
}

export async function createProfile(
  name: string,
  color: string
): Promise<AppConfig> {
  return invoke<AppConfig>("create_profile", { name, color });
}

export async function updateProfileMeta(
  profileId: string,
  name: string,
  color: string
): Promise<AppConfig> {
  return invoke<AppConfig>("update_profile_meta", { profileId, name, color });
}

export async function deleteProfile(profileId: string): Promise<AppConfig> {
  return invoke<AppConfig>("delete_profile", { profileId });
}

export async function setProfileTargetDevice(
  profileId: string,
  targetDeviceId: string | null
): Promise<AppConfig> {
  return invoke<AppConfig>("set_profile_target_device", {
    profileId,
    targetDeviceId,
  });
}

export async function updateProfileDsp(
  profileId: string,
  dsp: ProfileDspParams,
  activePresetId: string | null
): Promise<void> {
  return invoke<void>("update_profile_dsp", {
    profileId,
    dsp,
    activePresetId,
  });
}

export async function assignAppToProfile(
  appId: string,
  displayName: string,
  profileId: string | null
): Promise<AppConfig> {
  return invoke<AppConfig>("assign_app_to_profile", {
    appId,
    displayName,
    profileId,
  });
}

export async function saveCustomPreset(
  name: string,
  description: string,
  config: EqConfig
): Promise<AppConfig> {
  return invoke<AppConfig>("save_custom_preset", { name, description, config });
}

export async function deleteCustomPreset(presetId: string): Promise<AppConfig> {
  return invoke<AppConfig>("delete_custom_preset", { presetId });
}

export async function emergencyResetRouting(): Promise<EngineStatus> {
  return invoke<EngineStatus>("emergency_reset_routing");
}

export async function quitApp(): Promise<void> {
  return invoke<void>("quit_app");
}

export async function listenMeters(
  handler: (updates: ProfileMeterUpdate[]) => void
): Promise<UnlistenFn> {
  return listen<ProfileMeterUpdate[]>("voxshunt://meters", (event) => {
    handler(event.payload);
  });
}

export async function listenStateChanged(
  handler: () => void
): Promise<UnlistenFn> {
  return listen("voxshunt://state-changed", () => {
    handler();
  });
}
