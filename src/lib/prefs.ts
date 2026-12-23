import { invoke } from "@tauri-apps/api/core";

export interface WorkspaceProfile {
  id: string;
  name: string;
  root_path: string;
}

export interface Prefs {
  version: number;
  root_path: string | null;
  active_workspace_id?: string | null;
  workspaces?: WorkspaceProfile[];
  preferred_editor?: string | null;
  preferred_terminal?: string | null;
  auto_sync_enabled?: boolean;
  auto_sync_interval_mins?: number;
  keep_in_tray?: boolean;
  launch_agent_enabled?: boolean;
  last_sync_at?: string | null;
  github_accounts?: string[];
  updated_at: string;
}

export interface SyncSummary {
  workspaces_synced: number;
  repos_ok: number;
  repos_failed: number;
  finished_at: string;
}

export interface SetRootPathResponse {
  root_path: string;
}

export interface CommandErrorPayload {
  error: {
    code: string;
    message: string;
    fields?: Record<string, string[]>;
  };
}

export interface ParsedCommandError {
  code: string;
  message: string;
}

export async function getPrefs(): Promise<Prefs> {
  return invoke<Prefs>("get_prefs");
}

export async function setRootPath(
  request: { path: string } | { pick: true },
): Promise<SetRootPathResponse> {
  return invoke<SetRootPathResponse>("set_root_path", request);
}

export async function addWorkspace(
  request: { path: string; name?: string } | { pick: true; name?: string },
): Promise<Prefs> {
  return invoke<Prefs>("add_workspace", request);
}

export async function importParentWorkspaces(
  request: { path: string } | { pick: true },
): Promise<Prefs> {
  return invoke<Prefs>("import_parent_workspaces", request);
}

export async function switchWorkspace(id: string): Promise<Prefs> {
  return invoke<Prefs>("switch_workspace", { id });
}

export async function removeWorkspace(id: string): Promise<Prefs> {
  return invoke<Prefs>("remove_workspace", { id });
}

export async function updateToolPrefs(
  preferredEditor: string | null,
  preferredTerminal: string | null,
): Promise<Prefs> {
  return invoke<Prefs>("update_tool_prefs", {
    preferred_editor: preferredEditor,
    preferred_terminal: preferredTerminal,
  });
}

export async function updateDaemonPrefs(params: {
  autoSyncEnabled: boolean;
  autoSyncIntervalMins: number;
  keepInTray: boolean;
  launchAgentEnabled: boolean;
}): Promise<Prefs> {
  return invoke<Prefs>("update_daemon_prefs", {
    auto_sync_enabled: params.autoSyncEnabled,
    auto_sync_interval_mins: params.autoSyncIntervalMins,
    keep_in_tray: params.keepInTray,
    launch_agent_enabled: params.launchAgentEnabled,
  });
}

export async function syncNow(): Promise<SyncSummary> {
  return invoke<SyncSummary>("sync_now");
}

export async function updateGithubAccounts(accounts: string[]): Promise<Prefs> {
  return invoke<Prefs>("update_github_accounts", { accounts });
}

export function parseCommandError(err: unknown): ParsedCommandError {
  if (typeof err === "object" && err !== null && "error" in err) {
    const payload = (err as CommandErrorPayload).error;
    if (payload && typeof payload.code === "string") {
      return {
        code: payload.code,
        message: payload.message || "Unexpected command error.",
      };
    }
  }

  if (typeof err === "string") {
    try {
      const parsed = JSON.parse(err) as Partial<CommandErrorPayload>;
      if (parsed?.error?.code) {
        return {
          code: parsed.error.code,
          message: parsed.error.message || "Unexpected command error.",
        };
      }
    } catch {
      return { code: "unknown", message: err };
    }
  }

  if (err instanceof Error) {
    return { code: "unknown", message: err.message };
  }

  return { code: "unknown", message: "Unexpected error." };
}
