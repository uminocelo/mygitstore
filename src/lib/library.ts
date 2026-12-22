import { invoke } from "@tauri-apps/api/core";

export interface RepoStatus {
  branch: string | null;
  dirty: boolean;
  ahead: number | null;
  behind: number | null;
  upstream: string | null;
  error: string | null;
}

export type ActionKind = "fetch" | "pull" | "push";
export type ActionState = "queued" | "running" | "ok" | "error";

export interface ActionJob {
  id: string;
  repo_id: string;
  kind: ActionKind;
  state: ActionState;
  error_code: string | null;
  message: string | null;
  started_at: string | null;
  finished_at: string | null;
}

export interface RepoCard {
  id: string;
  name: string;
  path: string;
  status?: RepoStatus | null;
  action?: ActionJob | null;
}

export interface RunActionResponse {
  job: ActionJob;
}

export type BulkState = "running" | "done";

export interface BulkRun {
  id: string;
  kind: ActionKind;
  repo_ids: string[];
  jobs: ActionJob[];
  state: BulkState;
}

export interface RunBulkResponse {
  bulk: BulkRun;
}

export interface ActionProgressPayload {
  bulk_id?: string | null;
  job: ActionJob;
}

export interface ScanLibraryResponse {
  root_path: string;
  repos: RepoCard[];
}

export interface GetStatusResponse {
  statuses: Record<string, RepoStatus>;
}

export async function scanLibrary(
  rootPath?: string,
): Promise<ScanLibraryResponse> {
  return invoke<ScanLibraryResponse>(
    "scan_library",
    rootPath ? { root_path: rootPath } : {},
  );
}

export async function getStatus(paths: string[]): Promise<GetStatusResponse> {
  return invoke<GetStatusResponse>("get_status", { paths });
}

export async function openInFileManager(
  path: string,
): Promise<{ ok: boolean }> {
  return invoke<{ ok: boolean }>("open_in_file_manager", { path });
}

export async function openInEditor(path: string): Promise<{ ok: boolean }> {
  return invoke<{ ok: boolean }>("open_in_editor", { path });
}

export async function openInTerminal(path: string): Promise<{ ok: boolean }> {
  return invoke<{ ok: boolean }>("open_in_terminal", { path });
}

export async function runAction(
  path: string,
  kind: ActionKind,
): Promise<RunActionResponse> {
  return invoke<RunActionResponse>("run_action", { path, kind });
}

export async function runBulk(
  kind: ActionKind,
  paths?: string[],
  confirmed?: boolean,
): Promise<RunBulkResponse> {
  const payload: Record<string, unknown> = { kind };
  if (paths) payload.paths = paths;
  if (confirmed !== undefined) payload.confirmed = confirmed;
  return invoke<RunBulkResponse>("run_bulk", payload);
}
