import { invoke } from "@tauri-apps/api/core";

export interface RepoStatus {
  branch: string | null;
  dirty: boolean;
  ahead: number | null;
  behind: number | null;
  upstream: string | null;
  error: string | null;
}

export interface RepoCard {
  id: string;
  name: string;
  path: string;
  status?: RepoStatus | null;
  action?: unknown;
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
