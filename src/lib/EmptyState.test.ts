import { render, screen, fireEvent, waitFor } from "@testing-library/svelte";
import { describe, it, expect, vi, beforeEach } from "vitest";
import EmptyState from "./EmptyState.svelte";
import App from "../App.svelte";

const invokeMock = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
}));

describe("EmptyState", () => {
  it("renders onboarding copy and Choose folder CTA", () => {
    render(EmptyState);

    expect(
      screen.getByRole("heading", { name: /choose your library folder/i }),
    ).toBeTruthy();
    expect(
      screen.getByRole("button", { name: /choose folder/i }),
    ).toBeTruthy();
  });

  it("calls onChooseFolder when CTA is clicked", async () => {
    const onChooseFolder = vi.fn();
    render(EmptyState, { props: { onChooseFolder } });

    const button = screen.getByRole("button", { name: /choose folder/i });
    await fireEvent.click(button);

    expect(onChooseFolder).toHaveBeenCalledTimes(1);
  });
});

describe("App initial prefs and root selection", () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it("shows empty onboarding state when prefs root_path is null", async () => {
    invokeMock.mockResolvedValueOnce({
      version: 1,
      root_path: null,
      updated_at: "2026-12-22T15:30:00Z",
    });

    render(App);

    expect(await screen.findByText("MyGitStore")).toBeTruthy();
    expect(
      await screen.findByRole("button", { name: /choose folder/i }),
    ).toBeTruthy();
    expect(invokeMock).toHaveBeenCalledWith("get_prefs");
  });

  it("shows a visible error alert when get_prefs fails", async () => {
    invokeMock.mockRejectedValueOnce(new Error("prefs backend unavailable"));

    render(App);

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("prefs backend unavailable");
  });

  it("displays selected absolute path when Choose folder succeeds", async () => {
    invokeMock
      .mockResolvedValueOnce({
        version: 1,
        root_path: null,
        updated_at: "2026-12-22T15:30:00Z",
      })
      .mockResolvedValueOnce({
        root_path: "/Users/dev/Github",
      })
      .mockResolvedValueOnce({
        version: 1,
        root_path: "/Users/dev/Github",
        active_workspace_id: "/Users/dev/Github",
        workspaces: [
          {
            id: "/Users/dev/Github",
            name: "Github",
            root_path: "/Users/dev/Github",
          },
        ],
        updated_at: "2026-12-22T15:30:01Z",
      })
      .mockResolvedValueOnce({
        root_path: "/Users/dev/Github",
        repos: [],
      });

    render(App);

    const button = await screen.findByRole("button", {
      name: /choose folder/i,
    });
    await fireEvent.click(button);

    expect(invokeMock).toHaveBeenCalledWith("set_root_path", { pick: true });
    expect((await screen.findAllByText("/Users/dev/Github")).length).toBeGreaterThan(0);
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("keeps empty state unchanged without error when folder picker is cancelled", async () => {
    invokeMock
      .mockResolvedValueOnce({
        version: 1,
        root_path: null,
        updated_at: "2026-12-22T15:30:00Z",
      })
      .mockRejectedValueOnce({
        error: {
          code: "cancelled",
          message: "Folder selection was cancelled.",
        },
      });

    render(App);

    const button = await screen.findByRole("button", {
      name: /choose folder/i,
    });
    await fireEvent.click(button);

    expect(
      await screen.findByRole("button", { name: /choose folder/i }),
    ).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("shows validation error if set_root_path rejects with validation_failed", async () => {
    invokeMock
      .mockResolvedValueOnce({
        version: 1,
        root_path: null,
        updated_at: "2026-12-22T15:30:00Z",
      })
      .mockRejectedValueOnce({
        error: {
          code: "validation_failed",
          message: "Selected path must be a folder.",
        },
      });

    render(App);

    const button = await screen.findByRole("button", {
      name: /choose folder/i,
    });
    await fireEvent.click(button);

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Selected path must be a folder.");
  });

  it("reopens remembered root automatically on launch", async () => {
    invokeMock.mockImplementation((cmd: string) => {
      if (cmd === "get_prefs") {
        return Promise.resolve({
          version: 1,
          root_path: "/Users/dev/Github",
          updated_at: "2026-12-22T15:30:00Z",
        });
      }
      if (cmd === "scan_library") {
        return Promise.resolve({
          root_path: "/Users/dev/Github",
          repos: [
            {
              id: "/Users/dev/Github/auto-repo",
              name: "auto-repo",
              path: "/Users/dev/Github/auto-repo",
            },
          ],
        });
      }
      if (cmd === "get_status") {
        return Promise.resolve({ statuses: {} });
      }
      return Promise.reject(new Error(`Unexpected command: ${cmd}`));
    });

    render(App);

    expect(
      await screen.findByRole("heading", { name: "auto-repo" }),
    ).toBeTruthy();
    expect(
      screen.queryByRole("heading", { name: /choose your library folder/i }),
    ).toBeNull();
  });

  it("shows missing-root recovery prompt when scan_library returns root_missing", async () => {
    invokeMock.mockImplementation((cmd: string) => {
      if (cmd === "get_prefs") {
        return Promise.resolve({
          version: 1,
          root_path: "/Users/dev/DeletedGithub",
          updated_at: "2026-12-22T15:30:00Z",
        });
      }
      if (cmd === "scan_library") {
        return Promise.reject({
          error: {
            code: "root_missing",
            message: "Library root folder does not exist.",
          },
        });
      }
      return Promise.reject(new Error(`Unexpected command: ${cmd}`));
    });

    render(App);

    expect(
      await screen.findByRole("heading", { name: /library folder not found/i }),
    ).toBeTruthy();
    expect(
      screen.getByRole("button", { name: /choose new folder/i }),
    ).toBeTruthy();
  });

  it("switches workspace profile and reloads library", async () => {
    invokeMock.mockImplementation((cmd: string, args?: { id?: string }) => {
      if (cmd === "get_prefs") {
        return Promise.resolve({
          version: 1,
          root_path: "/Users/dev/Github/uminocelo",
          active_workspace_id: "/Users/dev/Github/uminocelo",
          workspaces: [
            {
              id: "/Users/dev/Github/uminocelo",
              name: "uminocelo",
              root_path: "/Users/dev/Github/uminocelo",
            },
            {
              id: "/Users/dev/Github/org-one",
              name: "org-one",
              root_path: "/Users/dev/Github/org-one",
            },
          ],
          updated_at: "2026-12-22T15:30:00Z",
        });
      }
      if (cmd === "switch_workspace") {
        return Promise.resolve({
          version: 1,
          root_path: args?.id ?? "/Users/dev/Github/org-one",
          active_workspace_id: args?.id ?? "/Users/dev/Github/org-one",
          workspaces: [
            {
              id: "/Users/dev/Github/uminocelo",
              name: "uminocelo",
              root_path: "/Users/dev/Github/uminocelo",
            },
            {
              id: "/Users/dev/Github/org-one",
              name: "org-one",
              root_path: "/Users/dev/Github/org-one",
            },
          ],
          updated_at: "2026-12-22T15:31:00Z",
        });
      }
      if (cmd === "scan_library") {
        return Promise.resolve({
          root_path: "/Users/dev/Github/org-one",
          repos: [
            {
              id: "/Users/dev/Github/org-one/service-api",
              name: "service-api",
              path: "/Users/dev/Github/org-one/service-api",
            },
          ],
        });
      }
      if (cmd === "get_status") {
        return Promise.resolve({ statuses: {} });
      }
      return Promise.reject(new Error(`Unexpected command: ${cmd}`));
    });

    render(App);

    await fireEvent.click(
      await screen.findByRole("button", { name: "org-one" }),
    );

    expect(invokeMock).toHaveBeenCalledWith("switch_workspace", {
      id: "/Users/dev/Github/org-one",
    });
    expect(
      await screen.findByRole("heading", { name: "service-api" }),
    ).toBeTruthy();
  });

  it("opens Settings modal and saves preferred editor and terminal", async () => {
    invokeMock.mockImplementation(
      (
        cmd: string,
        args?: {
          preferred_editor?: string | null;
          preferred_terminal?: string | null;
        },
      ) => {
        if (cmd === "get_prefs") {
          return Promise.resolve({
            version: 1,
            root_path: "/Users/dev/Github/uminocelo",
            active_workspace_id: "/Users/dev/Github/uminocelo",
            workspaces: [
              {
                id: "/Users/dev/Github/uminocelo",
                name: "uminocelo",
                root_path: "/Users/dev/Github/uminocelo",
              },
            ],
            preferred_editor: "cursor",
            preferred_terminal: "terminal",
            updated_at: "2026-12-22T15:30:00Z",
          });
        }
        if (cmd === "scan_library") {
          return Promise.resolve({
            root_path: "/Users/dev/Github/uminocelo",
            repos: [],
          });
        }
        if (cmd === "update_tool_prefs") {
          return Promise.resolve({
            version: 1,
            root_path: "/Users/dev/Github/uminocelo",
            active_workspace_id: "/Users/dev/Github/uminocelo",
            workspaces: [
              {
                id: "/Users/dev/Github/uminocelo",
                name: "uminocelo",
                root_path: "/Users/dev/Github/uminocelo",
              },
            ],
            preferred_editor: args?.preferred_editor ?? null,
            preferred_terminal: args?.preferred_terminal ?? null,
            updated_at: "2026-12-22T15:35:00Z",
          });
        }
        if (cmd === "update_daemon_prefs") {
          return Promise.resolve({
            version: 1,
            root_path: "/Users/dev/Github/uminocelo",
            active_workspace_id: "/Users/dev/Github/uminocelo",
            workspaces: [
              {
                id: "/Users/dev/Github/uminocelo",
                name: "uminocelo",
                root_path: "/Users/dev/Github/uminocelo",
              },
            ],
            preferred_editor: "zed",
            preferred_terminal: "ghostty",
            auto_sync_enabled: true,
            auto_sync_interval_mins: 15,
            keep_in_tray: true,
            launch_agent_enabled: false,
            updated_at: "2026-12-22T15:35:01Z",
          });
        }
        if (cmd === "update_github_accounts") {
          return Promise.resolve({
            version: 1,
            root_path: "/Users/dev/Github/uminocelo",
            active_workspace_id: "/Users/dev/Github/uminocelo",
            workspaces: [
              {
                id: "/Users/dev/Github/uminocelo",
                name: "uminocelo",
                root_path: "/Users/dev/Github/uminocelo",
              },
            ],
            preferred_editor: "zed",
            preferred_terminal: "ghostty",
            github_accounts: ["uminocelo", "work-org"],
            updated_at: "2026-12-22T15:35:02Z",
          });
        }
        return Promise.reject(new Error(`Unexpected command: ${cmd}`));
      },
    );

    render(App);

    await fireEvent.click(
      await screen.findByRole("button", { name: /^settings$/i }),
    );
    expect(
      screen.getByRole("dialog", { name: /settings/i }),
    ).toBeTruthy();

    await fireEvent.change(screen.getByLabelText(/code editor/i), {
      target: { value: "zed" },
    });
    await fireEvent.change(screen.getByLabelText(/^terminal$/i), {
      target: { value: "ghostty" },
    });
    await fireEvent.input(
      screen.getByLabelText(/github user or organization/i),
      { target: { value: "uminocelo" } },
    );
    await fireEvent.click(screen.getByRole("button", { name: /^add$/i }));
    await fireEvent.input(
      screen.getByLabelText(/github user or organization/i),
      { target: { value: "work-org" } },
    );
    await fireEvent.click(screen.getByRole("button", { name: /^add$/i }));

    await fireEvent.click(
      screen.getByRole("button", { name: /save settings/i }),
    );

    await waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });
    expect(invokeMock).toHaveBeenCalledWith("update_tool_prefs", {
      preferred_editor: "zed",
      preferred_terminal: "ghostty",
    });
    expect(invokeMock).toHaveBeenCalledWith("update_github_accounts", {
      accounts: ["uminocelo", "work-org"],
    });
  });
});
