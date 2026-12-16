import { useState } from "react";
import { Activity, Plus, Radio, Trash2 } from "lucide-react";
import type { AudioApp, ProfileConfig, RoutingRule } from "../types/audio";

interface AppRouterPanelProps {
  apps: AudioApp[];
  profiles: ProfileConfig[];
  rules: RoutingRule[];
  engineRunning: boolean;
  onAssignApp: (
    appId: string,
    displayName: string,
    profileId: string | null
  ) => void;
}

export function AppRouterPanel({
  apps,
  profiles,
  rules,
  engineRunning,
  onAssignApp,
}: AppRouterPanelProps) {
  const [manualExe, setManualExe] = useState("");
  const [manualProfile, setManualProfile] = useState(profiles[0]?.id ?? "");

  const ruleMap = new Map(
    rules.map((r) => [r.app_id.toLowerCase(), r.profile_id])
  );
  const runningAppIds = new Set(apps.map((a) => a.app_id.toLowerCase()));
  const offlineRules = rules.filter(
    (r) => !runningAppIds.has(r.app_id.toLowerCase())
  );

  const profileColor = (profileId: string | undefined) =>
    profiles.find((p) => p.id === profileId)?.color ?? "#49505e";

  const handleAddManualRule = (e: React.FormEvent) => {
    e.preventDefault();
    let exe = manualExe.trim().toLowerCase();
    if (!exe) return;
    if (!exe.endsWith(".exe")) exe = `${exe}.exe`;
    const stem = exe.replace(/\.exe$/i, "");
    const displayName = stem.charAt(0).toUpperCase() + stem.slice(1);
    const target = manualProfile || profiles[0]?.id;
    if (!target) return;
    onAssignApp(exe, displayName, target);
    setManualExe("");
  };

  return (
    <aside className="panel-industrial rounded-sm flex flex-col w-[308px] shrink-0 overflow-hidden">
      {/* Header */}
      <div className="px-3.5 py-2.5 border-b border-[#232731] flex items-center justify-between">
        <div className="flex items-center gap-2">
          <Radio size={14} className="text-[#d89b3c]" />
          <h2 className="text-xs font-bold uppercase tracking-[0.15em] text-[#f0ece3]">
            Signal Sources
          </h2>
        </div>
        <span className="font-mono-tech text-[10px] text-[#7c8391]">
          {apps.length} ACTIVE
        </span>
      </div>

      {/* Scrollable body */}
      <div className="flex-1 overflow-y-auto p-3 flex flex-col gap-4">
        {/* Live Windows Audio Sessions */}
        <div>
          <div className="flex items-center justify-between mb-2">
            <span className="font-mono-tech text-[10px] uppercase tracking-widest text-[#7f8694]">
              Running Audio Apps
            </span>
            {!engineRunning && rules.length > 0 && (
              <span className="font-mono-tech text-[9px] text-[#d89b3c]">
                STANDBY
              </span>
            )}
          </div>

          {apps.length === 0 ? (
            <div className="panel-well rounded-xs p-3 text-center">
              <Activity size={16} className="mx-auto mb-1.5 text-[#525866]" />
              <p className="text-[11px] text-[#8d94a3]">
                No active audio apps detected.
              </p>
              <p className="text-[10px] text-[#606775] mt-1">
                Start Spotify, a browser, Discord, or a game and it will appear
                here automatically.
              </p>
            </div>
          ) : (
            <div className="flex flex-col gap-2">
              {apps.map((app) => {
                const assignedProfileId = ruleMap.get(app.app_id.toLowerCase());
                const dotColor = assignedProfileId
                  ? profileColor(assignedProfileId)
                  : app.is_playing
                  ? "#5ba87a"
                  : "#474e5c";

                return (
                  <div
                    key={app.app_id}
                    className="panel-well rounded-xs p-2.5 flex flex-col gap-1.5"
                  >
                    <div className="flex items-center justify-between gap-2">
                      <div className="flex items-center gap-2 min-w-0">
                        <span
                          className={`w-2 h-2 rounded-full shrink-0 ${
                            app.is_playing ? "animate-pulse" : ""
                          }`}
                          style={{
                            backgroundColor: dotColor,
                            boxShadow: app.is_playing
                              ? `0 0 6px ${dotColor}`
                              : "none",
                          }}
                        />
                        <div className="min-w-0">
                          <div className="text-xs font-medium text-[#e6e2d8] truncate">
                            {app.display_name}
                          </div>
                          <div className="font-mono-tech text-[10px] text-[#6d7482] truncate">
                            {app.app_id}
                          </div>
                        </div>
                      </div>
                      {app.is_playing && (
                        <span className="font-mono-tech text-[9px] px-1.5 py-0.5 rounded-xs bg-[#17261e] text-[#7ed6a1] border border-[#2d4f3c] shrink-0">
                          LIVE
                        </span>
                      )}
                    </div>

                    <select
                      value={assignedProfileId ?? ""}
                      onChange={(e) =>
                        onAssignApp(
                          app.app_id,
                          app.display_name,
                          e.target.value ? e.target.value : null
                        )
                      }
                      className="w-full bg-[#15181f] text-[11px] text-[#e6e2d8] border border-[#2b313d] rounded-xs px-2 py-1 focus:outline-none focus:border-[#d89b3c]"
                    >
                      <option value="">Direct (Unrouted)</option>
                      {profiles.map((p) => (
                        <option key={p.id} value={p.id}>
                          Route → {p.name}
                        </option>
                      ))}
                    </select>
                  </div>
                );
              })}
            </div>
          )}
        </div>

        {/* Saved Rules for Offline Apps */}
        <div>
          <div className="flex items-center justify-between mb-2">
            <span className="font-mono-tech text-[10px] uppercase tracking-widest text-[#7f8694]">
              Saved Rules (Offline)
            </span>
            <span className="font-mono-tech text-[10px] text-[#5e6573]">
              {offlineRules.length}
            </span>
          </div>

          {offlineRules.length === 0 ? (
            <p className="text-[11px] text-[#616876] italic px-1">
              Assigned apps are remembered automatically when they launch next.
            </p>
          ) : (
            <div className="flex flex-col gap-1.5">
              {offlineRules.map((rule) => (
                <div
                  key={rule.app_id}
                  className="bg-[#101217] border border-[#222731] rounded-xs px-2.5 py-2 flex items-center justify-between gap-2"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center gap-1.5">
                      <span
                        className="w-1.5 h-1.5 rounded-full shrink-0"
                        style={{
                          backgroundColor: profileColor(rule.profile_id),
                        }}
                      />
                      <span className="text-xs text-[#d6d2c8] truncate">
                        {rule.display_name}
                      </span>
                    </div>
                    <div className="font-mono-tech text-[10px] text-[#646b78] truncate">
                      {rule.app_id}
                    </div>
                  </div>

                  <select
                    value={rule.profile_id}
                    onChange={(e) =>
                      onAssignApp(rule.app_id, rule.display_name, e.target.value)
                    }
                    className="bg-[#171a22] text-[10px] text-[#d8d4ca] border border-[#2b313d] rounded-xs px-1.5 py-1 max-w-[92px] focus:outline-none focus:border-[#d89b3c]"
                  >
                    {profiles.map((p) => (
                      <option key={p.id} value={p.id}>
                        {p.name}
                      </option>
                    ))}
                  </select>

                  <button
                    onClick={() =>
                      onAssignApp(rule.app_id, rule.display_name, null)
                    }
                    title="Remove auto-routing rule"
                    className="p-1 text-[#666d7c] hover:text-[#e07b72] cursor-pointer"
                  >
                    <Trash2 size={12} />
                  </button>
                </div>
              ))}
            </div>
          )}
        </div>
      </div>

      {/* Pre-register an executable rule */}
      <form
        onSubmit={handleAddManualRule}
        className="p-3 border-t border-[#232731] bg-[#0e1014] flex flex-col gap-1.5"
      >
        <span className="font-mono-tech text-[9px] uppercase tracking-widest text-[#727987]">
          Pre-assign Executable (.exe)
        </span>
        <div className="flex gap-1.5">
          <input
            type="text"
            value={manualExe}
            onChange={(e) => setManualExe(e.target.value)}
            placeholder="e.g. spotify.exe"
            className="flex-1 min-w-0 bg-[#15181f] text-xs text-[#e6e2d8] border border-[#2a2f39] rounded-xs px-2 py-1 focus:outline-none focus:border-[#d89b3c]"
          />
          <select
            value={manualProfile || profiles[0]?.id || ""}
            onChange={(e) => setManualProfile(e.target.value)}
            className="bg-[#15181f] text-[11px] text-[#e6e2d8] border border-[#2a2f39] rounded-xs px-1.5 py-1 max-w-[84px] focus:outline-none focus:border-[#d89b3c]"
          >
            {profiles.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
          <button
            type="submit"
            title="Add persistent routing rule"
            className="px-2 py-1 rounded-xs bg-[#2b2214] border border-[#d89b3c]/70 text-[#f2b84b] hover:bg-[#3a2d19] cursor-pointer"
          >
            <Plus size={14} />
          </button>
        </div>
      </form>
    </aside>
  );
}
