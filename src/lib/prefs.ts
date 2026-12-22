import { invoke } from "@tauri-apps/api/core";

export interface Prefs {
  version: number;
  root_path: string | null;
  updated_at: string;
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
