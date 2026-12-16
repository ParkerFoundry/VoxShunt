import { useCallback, useEffect, useRef, useState } from "react";
import { Plus, AlertCircle } from "lucide-react";
import * as api from "./api/tauri";
import type {
  AppConfig,
  AudioApp,
  AudioDevice,
  EngineStatus,
  EqConfig,
  EqPreset,
  MeterSnapshot,
  ProfileDspParams,
} from "./types/audio";
import { HeaderBar } from "./components/HeaderBar";
import { ChannelStrip } from "./components/ChannelStrip";
import { EqPanel } from "./components/EqPanel";
import { AppRouterPanel } from "./components/AppRouterPanel";
import { SettingsModal } from "./components/SettingsModal";
import { NewProfileModal } from "./components/NewProfileModal";

export function App() {
  const [config, setConfig] = useState<AppConfig | null>(null);
  const [devices, setDevices] = useState<AudioDevice[]>([]);
  const [apps, setApps] = useState<AudioApp[]>([]);
  const [status, setStatus] = useState<EngineStatus>({
    running: false,
    virtual_sink_id: null,
    virtual_sink_name: null,
    active_captures: 0,
    active_renders: 0,
    sample_rate: 48000,
    last_error: null,
  });
  const [builtinPresets, setBuiltinPresets] = useState<EqPreset[]>([]);
  const [meters, setMeters] = useState<Record<string, MeterSnapshot>>({});
  const [selectedProfileId, setSelectedProfileId] = useState<string>("");
  const [refreshing, setRefreshing] = useState(false);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [newProfileOpen, setNewProfileOpen] = useState(false);
  const [bannerError, setBannerError] = useState<string | null>(null);

  const dspSyncTimerRef = useRef<number | null>(null);

  const loadFullState = useCallback(async () => {
    if (!api.isTauriEnv()) return;
    try {
      const data = await api.getFullState();
      setConfig(data.config);
      setDevices(data.devices);
      setApps(data.apps);
      setStatus(data.status);
      setBuiltinPresets(data.builtin_presets);
      setSelectedProfileId((prev) =>
        data.config.profiles.some((p) => p.id === prev)
          ? prev
          : data.config.profiles[0]?.id ?? ""
      );
      setBannerError(null);
    } catch (err) {
      setBannerError(String(err));
    }
  }, []);

  const refreshEnv = useCallback(async (showSpinner = false) => {
    if (!api.isTauriEnv()) return;
    if (showSpinner) setRefreshing(true);
    try {
      const snap = await api.refreshAudioEnvironment();
      setDevices(snap.devices);
      setApps(snap.apps);
      setStatus(snap.status);
    } catch (err) {
      setBannerError(String(err));
    } finally {
      if (showSpinner) {
        window.setTimeout(() => setRefreshing(false), 260);
      }
    }
  }, []);

  useEffect(() => {
    loadFullState();

    if (!api.isTauriEnv()) return;

    let unlistenMeters: (() => void) | undefined;
    let unlistenState: (() => void) | undefined;

    api
      .listenMeters((updates) => {
        setMeters((prev) => {
          const next = { ...prev };
          for (const u of updates) {
            next[u.profile_id] = u.meter;
          }
          return next;
        });
      })
      .then((fn) => {
        unlistenMeters = fn;
      });

    api
      .listenStateChanged(() => {
        loadFullState();
      })
      .then((fn) => {
        unlistenState = fn;
      });

    // Periodic lightweight refresh of running apps & hot-plugged devices.
    const poll = window.setInterval(() => {
      refreshEnv(false);
    }, 2500);

    return () => {
      window.clearInterval(poll);
      unlistenMeters?.();
      unlistenState?.();
    };
  }, [loadFullState, refreshEnv]);

  const pushProfileDsp = useCallback(
    (
      profileId: string,
      dsp: ProfileDspParams,
      activePresetId: string | null
    ) => {
      // Optimistic local state for 60 FPS UI responsiveness.
      setConfig((prev) => {
        if (!prev) return prev;
        return {
          ...prev,
          profiles: prev.profiles.map((p) =>
            p.id === profileId
              ? { ...p, dsp, active_preset_id: activePresetId }
              : p
          ),
        };
      });

      if (!api.isTauriEnv()) return;

      // Coalesce high-frequency slider drags slightly while staying practically instant (~16 ms).
      if (dspSyncTimerRef.current !== null) {
        window.clearTimeout(dspSyncTimerRef.current);
      }
      dspSyncTimerRef.current = window.setTimeout(() => {
        api.updateProfileDsp(profileId, dsp, activePresetId).catch((err) => {
          setBannerError(String(err));
        });
      }, 16);
    },
    []
  );

  const handleToggleEngine = async () => {
    try {
      const next = await api.setEngineRunning(!status.running);
      setStatus(next);
      setBannerError(null);
      window.setTimeout(() => refreshEnv(false), 350);
    } catch (err) {
      setBannerError(String(err));
    }
  };

  const handleSelectVirtualSink = async (deviceId: string | null) => {
    try {
      const data = await api.setVirtualSink(deviceId);
      setConfig(data.config);
      setDevices(data.devices);
      setApps(data.apps);
      setStatus(data.status);
      setBannerError(null);
    } catch (err) {
      setBannerError(String(err));
    }
  };

  const handleUpdateSettings = async (
    minimizeToTray: boolean,
    autoStartEngine: boolean
  ) => {
    try {
      const next = await api.updateSettings(minimizeToTray, autoStartEngine);
      setConfig(next);
    } catch (err) {
      setBannerError(String(err));
    }
  };

  const handleCreateProfile = async (name: string, color: string) => {
    try {
      const next = await api.createProfile(name, color);
      setConfig(next);
      const created = next.profiles[next.profiles.length - 1];
      if (created) setSelectedProfileId(created.id);
    } catch (err) {
      setBannerError(String(err));
    }
  };

  const handleDeleteProfile = async (profileId: string) => {
    try {
      const next = await api.deleteProfile(profileId);
      setConfig(next);
      if (selectedProfileId === profileId) {
        setSelectedProfileId(next.profiles[0]?.id ?? "");
      }
    } catch (err) {
      setBannerError(String(err));
    }
  };

  const handleTargetDeviceChange = async (
    profileId: string,
    targetDeviceId: string | null
  ) => {
    try {
      const next = await api.setProfileTargetDevice(profileId, targetDeviceId);
      setConfig(next);
    } catch (err) {
      setBannerError(String(err));
    }
  };

  const handleAssignApp = async (
    appId: string,
    displayName: string,
    profileId: string | null
  ) => {
    try {
      const next = await api.assignAppToProfile(appId, displayName, profileId);
      setConfig(next);
      window.setTimeout(() => refreshEnv(false), 350);
    } catch (err) {
      setBannerError(String(err));
    }
  };

  const handleSaveCustomPreset = async (name: string, eqCfg: EqConfig) => {
    try {
      const next = await api.saveCustomPreset(name, "", eqCfg);
      setConfig(next);
    } catch (err) {
      setBannerError(String(err));
    }
  };

  const handleDeleteCustomPreset = async (presetId: string) => {
    try {
      const next = await api.deleteCustomPreset(presetId);
      setConfig(next);
    } catch (err) {
      setBannerError(String(err));
    }
  };

  const handleEmergencyReset = async () => {
    try {
      const next = await api.emergencyResetRouting();
      setStatus(next);
      setBannerError(null);
      window.setTimeout(() => refreshEnv(false), 300);
    } catch (err) {
      setBannerError(String(err));
    }
  };

  if (!config) {
    return (
      <div className="h-full flex items-center justify-center bg-[#0b0c0e] font-mono-tech text-xs tracking-widest uppercase text-[#8b8f99]">
        Initializing VoxShunt Conduit...
      </div>
    );
  }

  const selectedProfile =
    config.profiles.find((p) => p.id === selectedProfileId) ??
    config.profiles[0];

  return (
    <div className="h-full flex flex-col bg-[#0b0c0e] text-[#e6e2d8] overflow-hidden">
      <HeaderBar
        devices={devices}
        virtualSinkId={config.virtual_sink_id}
        status={status}
        refreshing={refreshing}
        onSelectVirtualSink={handleSelectVirtualSink}
        onToggleEngine={handleToggleEngine}
        onRefresh={() => refreshEnv(true)}
        onEmergencyReset={handleEmergencyReset}
        onOpenSettings={() => setSettingsOpen(true)}
        onQuitApp={() => api.quitApp()}
      />

      {(bannerError || status.last_error) && (
        <div className="mx-3 mt-2 px-3 py-1.5 rounded-xs bg-[#2a1516] border border-[#c0392b]/60 text-xs text-[#ffb0a8] flex items-center justify-between gap-2 shrink-0">
          <div className="flex items-center gap-2 min-w-0">
            <AlertCircle size={14} className="shrink-0 text-[#e74c3c]" />
            <span className="truncate">{bannerError ?? status.last_error}</span>
          </div>
          {bannerError && (
            <button
              onClick={() => setBannerError(null)}
              className="text-[10px] uppercase tracking-wider underline cursor-pointer shrink-0"
            >
              Dismiss
            </button>
          )}
        </div>
      )}

      {/* Main Console Workspace */}
      <main className="flex-1 min-h-0 flex gap-3 p-3 overflow-hidden">
        {/* Left: Mixer Channel Strips + Parametric EQ Deck */}
        <div className="flex-1 min-w-0 flex flex-col gap-3 overflow-hidden">
          {/* Horizontal Channel Strips */}
          <div className="flex items-stretch gap-3 overflow-x-auto pb-1 flex-1 min-h-0">
            {config.profiles.map((profile) => (
              <ChannelStrip
                key={profile.id}
                profile={profile}
                devices={devices}
                virtualSinkId={config.virtual_sink_id}
                rules={config.rules}
                meter={meters[profile.id]}
                selected={selectedProfile?.id === profile.id}
                canDelete={config.profiles.length > 1}
                onSelect={() => setSelectedProfileId(profile.id)}
                onVolumeChange={(volume) =>
                  pushProfileDsp(
                    profile.id,
                    { ...profile.dsp, volume },
                    profile.active_preset_id
                  )
                }
                onToggleMute={() =>
                  pushProfileDsp(
                    profile.id,
                    { ...profile.dsp, muted: !profile.dsp.muted },
                    profile.active_preset_id
                  )
                }
                onToggleEq={() =>
                  pushProfileDsp(
                    profile.id,
                    {
                      ...profile.dsp,
                      eq: {
                        ...profile.dsp.eq,
                        enabled: !profile.dsp.eq.enabled,
                      },
                    },
                    profile.active_preset_id
                  )
                }
                onTargetDeviceChange={(devId) =>
                  handleTargetDeviceChange(profile.id, devId)
                }
                onDelete={() => handleDeleteProfile(profile.id)}
              />
            ))}

            {/* Add Profile Tile */}
            <button
              onClick={() => setNewProfileOpen(true)}
              className="w-[104px] shrink-0 rounded-sm border border-dashed border-[#2c313d] bg-[#0f1116]/60 hover:bg-[#151820] hover:border-[#d89b3c]/70 text-[#727987] hover:text-[#f2b84b] flex flex-col items-center justify-center gap-2 transition cursor-pointer"
            >
              <div className="w-8 h-8 rounded-full border border-current flex items-center justify-center">
                <Plus size={16} />
              </div>
              <span className="font-mono-tech text-[10px] uppercase tracking-widest">
                Add Bus
              </span>
            </button>
          </div>

          {/* Parametric EQ Deck for Selected Profile */}
          {selectedProfile && (
            <EqPanel
              profile={selectedProfile}
              builtinPresets={builtinPresets}
              customPresets={config.custom_presets}
              onUpdateEq={(eq, presetId) =>
                pushProfileDsp(
                  selectedProfile.id,
                  { ...selectedProfile.dsp, eq },
                  presetId
                )
              }
              onSavePreset={handleSaveCustomPreset}
              onDeleteCustomPreset={handleDeleteCustomPreset}
            />
          )}
        </div>

        {/* Right: Running Apps & Saved Rules */}
        <AppRouterPanel
          apps={apps}
          profiles={config.profiles}
          rules={config.rules}
          engineRunning={status.running}
          onAssignApp={handleAssignApp}
        />
      </main>

      <SettingsModal
        open={settingsOpen}
        config={config}
        devices={devices}
        status={status}
        onClose={() => setSettingsOpen(false)}
        onSelectVirtualSink={handleSelectVirtualSink}
        onUpdateSettings={handleUpdateSettings}
        onEmergencyReset={handleEmergencyReset}
      />

      <NewProfileModal
        open={newProfileOpen}
        onClose={() => setNewProfileOpen(false)}
        onCreate={handleCreateProfile}
      />
    </div>
  );
}
export default App;
