import { render, screen, fireEvent } from "@testing-library/svelte";
import { describe, it, expect, vi, beforeEach } from "vitest";
import RepoCardGrid from "./RepoCardGrid.svelte";
import App from "../App.svelte";

const invokeMock = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
}));

vi.mock("@tauri-apps/api/event", () => ({
  listen: vi.fn().mockResolvedValue(() => {}),
}));

describe("RepoCardGrid", () => {
  it("renders non-error empty message when repos list is empty", () => {
    render(RepoCardGrid, {
      props: {
        rootPath: "/Users/dev/Github",
        repos: [],
      },
    });

    expect(
      screen.getByRole("heading", {
        name: /no git repositories found in this folder/i,
      }),
    ).toBeTruthy();
    expect(screen.queryByRole("alert")).toBeNull();
  });

  it("renders N repo cards with their names", () => {
    render(RepoCardGrid, {
      props: {
        rootPath: "/Users/dev/Github",
        repos: [
          { id: "/Users/dev/Github/alpha", name: "alpha", path: "/Users/dev/Github/alpha" },
          { id: "/Users/dev/Github/beta", name: "beta", path: "/Users/dev/Github/beta" },
        ],
      },
    });

    expect(screen.getByRole("heading", { name: "alpha" })).toBeTruthy();
    expect(screen.getByRole("heading", { name: "beta" })).toBeTruthy();
    expect(screen.getByText("2 repos")).toBeTruthy();
  });

  it("renders in-sync, dirty, ahead/behind, and no-upstream status badges", () => {
    render(RepoCardGrid, {
      props: {
        rootPath: "/Users/dev/Github",
        repos: [
          { id: "/r/synced", name: "synced", path: "/r/synced" },
          { id: "/r/dirty", name: "dirty", path: "/r/dirty" },
          { id: "/r/local", name: "local", path: "/r/local" },
        ],
        statuses: {
          "/r/synced": {
            branch: "main",
            dirty: false,
            ahead: 0,
            behind: 0,
            upstream: "origin/main",
            error: null,
          },
          "/r/dirty": {
            branch: "feat/x",
            dirty: true,
            ahead: 2,
            behind: 1,
            upstream: "origin/feat/x",
            error: null,
          },
          "/r/local": {
            branch: "draft",
            dirty: false,
            ahead: null,
            behind: null,
            upstream: null,
            error: null,
          },
        },
      },
    });

    expect(screen.getByText("main")).toBeTruthy();
    expect(screen.getByText("In sync")).toBeTruthy();
    expect(screen.getByText("feat/x")).toBeTruthy();
    expect(screen.getByText("Dirty")).toBeTruthy();
    expect(screen.getByText("↑2")).toBeTruthy();
    expect(screen.getByText("↓1")).toBeTruthy();
    expect(screen.getByText("draft")).toBeTruthy();
    expect(screen.getByText("No upstream")).toBeTruthy();
  });

  it("calls onRefresh when Refresh is clicked", async () => {
    const onRefresh = vi.fn();
    render(RepoCardGrid, {
      props: {
        rootPath: "/Users/dev/Github",
        repos: [],
        onRefresh,
      },
    });

    await fireEvent.click(screen.getByRole("button", { name: /refresh/i }));
    expect(onRefresh).toHaveBeenCalledTimes(1);
  });

  it("calls onOpenFolder when Open folder is clicked", async () => {
    const onOpenFolder = vi.fn();
    const repo = {
      id: "/Users/dev/Github/alpha",
      name: "alpha",
      path: "/Users/dev/Github/alpha",
    };
    render(RepoCardGrid, {
      props: {
        rootPath: "/Users/dev/Github",
        repos: [repo],
        onOpenFolder,
      },
    });

    await fireEvent.click(screen.getByRole("button", { name: /open folder/i }));
    expect(onOpenFolder).toHaveBeenCalledWith(repo);
  });

  it("renders running, ok, and per-card error action states", () => {
    render(RepoCardGrid, {
      props: {
        rootPath: "/Users/dev/Github",
        repos: [
          { id: "/r/running", name: "running", path: "/r/running" },
          { id: "/r/ok", name: "ok", path: "/r/ok" },
          { id: "/r/err", name: "err", path: "/r/err" },
        ],
        actions: {
          "/r/running": {
            id: "j1",
            repo_id: "/r/running",
            kind: "fetch",
            state: "running",
            error_code: null,
            message: null,
            started_at: null,
            finished_at: null,
          },
          "/r/ok": {
            id: "j2",
            repo_id: "/r/ok",
            kind: "pull",
            state: "ok",
            error_code: null,
            message: null,
            started_at: null,
            finished_at: null,
          },
          "/r/err": {
            id: "j3",
            repo_id: "/r/err",
            kind: "push",
            state: "error",
            error_code: "no_upstream",
            message: "No upstream branch configured.",
            started_at: null,
            finished_at: null,
          },
        },
      },
    });

    const fetchingBtn = screen.getByRole("button", {
      name: /fetching…/i,
    }) as HTMLButtonElement;
    expect(fetchingBtn.disabled).toBe(true);
    expect(screen.getByText("Pulled")).toBeTruthy();
    expect(screen.getByText("No upstream branch configured.")).toBeTruthy();
  });

  it("renders bulk running progress and mixed completion summary", () => {
    const { rerender } = render(RepoCardGrid, {
      props: {
        rootPath: "/Users/dev/Github",
        repos: [
          { id: "/r/a", name: "alpha", path: "/r/a" },
          { id: "/r/b", name: "beta", path: "/r/b" },
        ],
        actions: {
          "/r/a": {
            id: "j1",
            repo_id: "/r/a",
            kind: "fetch",
            state: "ok",
            error_code: null,
            message: null,
            started_at: null,
            finished_at: null,
          },
          "/r/b": {
            id: "j2",
            repo_id: "/r/b",
            kind: "fetch",
            state: "queued",
            error_code: null,
            message: null,
            started_at: null,
            finished_at: null,
          },
        },
        bulkRun: {
          id: "bulk-1",
          kind: "fetch",
          repo_ids: ["/r/a", "/r/b"],
          state: "running",
          jobs: [
            {
              id: "j1",
              repo_id: "/r/a",
              kind: "fetch",
              state: "ok",
              error_code: null,
              message: null,
              started_at: null,
              finished_at: null,
            },
            {
              id: "j2",
              repo_id: "/r/b",
              kind: "fetch",
              state: "queued",
              error_code: null,
              message: null,
              started_at: null,
              finished_at: null,
            },
          ],
        },
      },
    });

    expect(screen.getByText(/running bulk fetch/i)).toBeTruthy();
    expect(screen.getByText("1 / 2 done")).toBeTruthy();
    expect(screen.getByText("Queued")).toBeTruthy();

    void rerender({
      rootPath: "/Users/dev/Github",
      repos: [
        { id: "/r/a", name: "alpha", path: "/r/a" },
        { id: "/r/b", name: "beta", path: "/r/b" },
      ],
      bulkRun: {
        id: "bulk-1",
        kind: "fetch",
        repo_ids: ["/r/a", "/r/b"],
        state: "done",
        jobs: [
          {
            id: "j1",
            repo_id: "/r/a",
            kind: "fetch",
            state: "ok",
            error_code: null,
            message: null,
            started_at: null,
            finished_at: null,
          },
          {
            id: "j2",
            repo_id: "/r/b",
            kind: "fetch",
            state: "error",
            error_code: "auth_failed",
            message: "Authentication failed.",
            started_at: null,
            finished_at: null,
          },
        ],
      },
    });

    expect(screen.getByText(/bulk fetch complete:/i)).toBeTruthy();
    expect(screen.getByText("1 succeeded, 1 failed")).toBeTruthy();
    expect(screen.getByText("Authentication failed.")).toBeTruthy();
  });

  it("filters cards by search query", async () => {
    const onSearchChange = vi.fn();
    render(RepoCardGrid, {
      props: {
        rootPath: "/Users/dev/Github",
        repos: [
          { id: "/r/a", name: "alpha-app", path: "/r/a" },
          { id: "/r/b", name: "beta-tool", path: "/r/b" },
        ],
        searchQuery: "alpha",
        onSearchChange,
      },
    });

    expect(screen.getByRole("heading", { name: "alpha-app" })).toBeTruthy();
    expect(screen.queryByRole("heading", { name: "beta-tool" })).toBeNull();

    const searchInput = screen.getByRole("searchbox", {
      name: /search repositories/i,
    });
    await fireEvent.input(searchInput, { target: { value: "beta" } });
    expect(onSearchChange).toHaveBeenCalledWith("beta");
  });

  it("filters cards by Updates, Modified, and Local Only tabs", async () => {
    const onFilterChange = vi.fn();
    const repos = [
      { id: "/r/u", name: "needs-update", path: "/r/u" },
      { id: "/r/d", name: "dirty-repo", path: "/r/d" },
      { id: "/r/l", name: "local-only", path: "/r/l" },
    ];
    const statuses = {
      "/r/u": {
        branch: "main",
        dirty: false,
        ahead: 0,
        behind: 2,
        upstream: "origin/main",
        error: null,
      },
      "/r/d": {
        branch: "main",
        dirty: true,
        ahead: 0,
        behind: 0,
        upstream: "origin/main",
        error: null,
      },
      "/r/l": {
        branch: "main",
        dirty: false,
        ahead: null,
        behind: null,
        upstream: null,
        error: null,
      },
    };

    const { rerender } = render(RepoCardGrid, {
      props: {
        rootPath: "/Users/dev/Github",
        repos,
        statuses,
        activeFilter: "updates",
        onFilterChange,
      },
    });

    expect(screen.getByRole("heading", { name: "needs-update" })).toBeTruthy();
    expect(screen.queryByRole("heading", { name: "dirty-repo" })).toBeNull();
    expect(screen.queryByRole("heading", { name: "local-only" })).toBeNull();

    await rerender({
      rootPath: "/Users/dev/Github",
      repos,
      statuses,
      activeFilter: "dirty",
      onFilterChange,
    });
    expect(screen.getByRole("heading", { name: "dirty-repo" })).toBeTruthy();
    expect(screen.queryByRole("heading", { name: "needs-update" })).toBeNull();

    await rerender({
      rootPath: "/Users/dev/Github",
      repos,
      statuses,
      activeFilter: "local",
      onFilterChange,
    });
    expect(screen.getByRole("heading", { name: "local-only" })).toBeTruthy();
    expect(screen.queryByRole("heading", { name: "dirty-repo" })).toBeNull();

    await fireEvent.click(screen.getByRole("tab", { name: "Updates" }));
    expect(onFilterChange).toHaveBeenCalledWith("updates");
  });

  it("calls onOpenEditor and onOpenTerminal when clicked", async () => {
    const onOpenEditor = vi.fn();
    const onOpenTerminal = vi.fn();
    const repo = { id: "/r/a", name: "alpha", path: "/r/a" };

    render(RepoCardGrid, {
      props: {
        rootPath: "/Users/dev/Github",
        repos: [repo],
        onOpenEditor,
        onOpenTerminal,
      },
    });

    await fireEvent.click(screen.getByRole("button", { name: /^editor$/i }));
    expect(onOpenEditor).toHaveBeenCalledWith(repo);

    await fireEvent.click(screen.getByRole("button", { name: /^terminal$/i }));
    expect(onOpenTerminal).toHaveBeenCalledWith(repo);
  });
});

describe("App library scan and status loading", () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it("scans library on startup, loads per-card status, and updates on Refresh", async () => {
    invokeMock.mockImplementation((cmd: string, args?: { paths?: string[] }) => {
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
              id: "/Users/dev/Github/myplaystore",
              name: "myplaystore",
              path: "/Users/dev/Github/myplaystore",
            },
          ],
        });
      }
      if (cmd === "get_status") {
        const path = args?.paths?.[0] ?? "";
        return Promise.resolve({
          statuses: {
            [path]: {
              branch: "main",
              dirty: false,
              ahead: 0,
              behind: 0,
              upstream: "origin/main",
              error: null,
            },
          },
        });
      }
      return Promise.reject(new Error(`Unexpected command: ${cmd}`));
    });

    render(App);

    expect(
      await screen.findByRole("heading", { name: "myplaystore" }),
    ).toBeTruthy();
    expect(await screen.findByText("In sync")).toBeTruthy();
    expect(invokeMock).toHaveBeenCalledWith("get_status", {
      paths: ["/Users/dev/Github/myplaystore"],
    });
  });

  it("shows an error alert when open_in_file_manager fails", async () => {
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
              id: "/Users/dev/Github/deleted-repo",
              name: "deleted-repo",
              path: "/Users/dev/Github/deleted-repo",
            },
          ],
        });
      }
      if (cmd === "get_status") {
        return Promise.resolve({ statuses: {} });
      }
      if (cmd === "open_in_file_manager") {
        return Promise.reject({
          error: {
            code: "path_missing",
            message: "Repository folder no longer exists.",
          },
        });
      }
      return Promise.reject(new Error(`Unexpected command: ${cmd}`));
    });

    render(App);

    await fireEvent.click(
      await screen.findByRole("button", { name: /open folder/i }),
    );

    const alert = await screen.findByRole("alert");
    expect(alert.textContent).toContain("Repository folder no longer exists.");
    expect(invokeMock).toHaveBeenCalledWith("open_in_file_manager", {
      path: "/Users/dev/Github/deleted-repo",
    });
  });

  it("runs fetch on a card and refreshes its status on success", async () => {
    let statusCalls = 0;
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
              id: "/Users/dev/Github/alpha",
              name: "alpha",
              path: "/Users/dev/Github/alpha",
            },
          ],
        });
      }
      if (cmd === "get_status") {
        statusCalls += 1;
        return Promise.resolve({
          statuses: {
            "/Users/dev/Github/alpha": {
              branch: "main",
              dirty: false,
              ahead: 0,
              behind: statusCalls === 1 ? 1 : 0,
              upstream: "origin/main",
              error: null,
            },
          },
        });
      }
      if (cmd === "run_action") {
        return Promise.resolve({
          job: {
            id: "job-1",
            repo_id: "/Users/dev/Github/alpha",
            kind: "fetch",
            state: "ok",
            error_code: null,
            message: null,
            started_at: "2026-12-22T15:30:00Z",
            finished_at: "2026-12-22T15:30:01Z",
          },
        });
      }
      return Promise.reject(new Error(`Unexpected command: ${cmd}`));
    });

    render(App);

    expect(await screen.findByText("↓1")).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: /^fetch$/i }));

    expect(invokeMock).toHaveBeenCalledWith("run_action", {
      path: "/Users/dev/Github/alpha",
      kind: "fetch",
    });
    expect(await screen.findByText("In sync")).toBeTruthy();
    expect(screen.getByText("Fetched")).toBeTruthy();
  });

  it("requires confirmation before running bulk push", async () => {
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
              id: "/Users/dev/Github/alpha",
              name: "alpha",
              path: "/Users/dev/Github/alpha",
            },
          ],
        });
      }
      if (cmd === "get_status") {
        return Promise.resolve({ statuses: {} });
      }
      if (cmd === "run_bulk") {
        return Promise.resolve({
          bulk: {
            id: "bulk-push-1",
            kind: "push",
            repo_ids: ["/Users/dev/Github/alpha"],
            state: "running",
            jobs: [],
          },
        });
      }
      return Promise.reject(new Error(`Unexpected command: ${cmd}`));
    });

    render(App);

    await fireEvent.click(
      await screen.findByRole("button", { name: /^bulk push$/i }),
    );
    expect(
      screen.getByRole("dialog", { name: /confirm bulk push/i }),
    ).toBeTruthy();
    expect(invokeMock).not.toHaveBeenCalledWith("run_bulk", expect.anything());

    await fireEvent.click(screen.getByRole("button", { name: /^cancel$/i }));
    expect(screen.queryByRole("dialog")).toBeNull();
    expect(invokeMock).not.toHaveBeenCalledWith("run_bulk", expect.anything());

    await fireEvent.click(screen.getByRole("button", { name: /^bulk push$/i }));
    await fireEvent.click(
      screen.getByRole("button", { name: /^confirm push$/i }),
    );

    expect(invokeMock).toHaveBeenCalledWith("run_bulk", {
      kind: "push",
      paths: ["/Users/dev/Github/alpha"],
      confirmed: true,
    });
  });

  it("shows succeeded details toggle and retries failed repo from bulk report", async () => {
    const onRetryBulkJob = vi.fn();
    const onDismissBulkReport = vi.fn();

    render(RepoCardGrid, {
      props: {
        rootPath: "/Users/dev/Github",
        repos: [
          { id: "/r/a", name: "alpha", path: "/r/a" },
          { id: "/r/b", name: "beta", path: "/r/b" },
        ],
        bulkRun: {
          id: "bulk-1",
          kind: "pull",
          repo_ids: ["/r/a", "/r/b"],
          state: "done",
          jobs: [
            {
              id: "j1",
              repo_id: "/r/a",
              kind: "pull",
              state: "ok",
              error_code: null,
              message: null,
              started_at: null,
              finished_at: null,
            },
            {
              id: "j2",
              repo_id: "/r/b",
              kind: "pull",
              state: "error",
              error_code: "git_failed",
              message: "Merge conflict",
              started_at: null,
              finished_at: null,
            },
          ],
        },
        onRetryBulkJob,
        onDismissBulkReport,
      },
    });

    await fireEvent.click(
      screen.getByRole("button", { name: /show details/i }),
    );
    expect(screen.getByText(/pulled/i)).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: /^retry$/i }));
    expect(onRetryBulkJob).toHaveBeenCalledWith("/r/b", "pull");

    await fireEvent.click(screen.getByRole("button", { name: /dismiss/i }));
    expect(onDismissBulkReport).toHaveBeenCalledTimes(1);
  });

  it("opens RepoDetail page when clicking a repo card", async () => {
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
              id: "/Users/dev/Github/myplaystore",
              name: "myplaystore",
              path: "/Users/dev/Github/myplaystore",
            },
          ],
        });
      }
      if (cmd === "get_status") {
        return Promise.resolve({ statuses: {} });
      }
      if (cmd === "get_repo_detail") {
        return Promise.resolve({
          id: "/Users/dev/Github/myplaystore",
          name: "myplaystore",
          path: "/Users/dev/Github/myplaystore",
          status: {
            branch: "main",
            dirty: false,
            ahead: 0,
            behind: 0,
            upstream: "origin/main",
            error: null,
          },
          remotes: [
            {
              name: "origin",
              fetch_url: "https://github.com/uminocelo/myplaystore.git",
              push_url: "https://github.com/uminocelo/myplaystore.git",
            },
          ],
          branches: [
            {
              name: "main",
              is_current: true,
              is_remote: false,
              upstream: "origin/main",
              last_commit_sha: "abc1234",
              last_commit_subject: "feat: initial",
              last_commit_relative: "2 hours ago",
            },
          ],
          commits: [
            {
              sha: "abc123456789",
              short_sha: "abc1234",
              parents: [],
              refs: ["HEAD -> main", "origin/main"],
              subject: "feat: initial",
              author: "Dev",
              relative_date: "2 hours ago",
            },
          ],
          worktrees: [
            {
              path: "/Users/dev/Github/myplaystore",
              head: "abc1234",
              branch: "main",
              is_bare: false,
              is_detached: false,
            },
          ],
          changed_files: [],
        });
      }
      return Promise.reject(new Error(`Unexpected command: ${cmd}`));
    });

    render(App);

    await fireEvent.click(
      await screen.findByRole("button", { name: /open myplaystore details/i }),
    );

    expect(invokeMock).toHaveBeenCalledWith("get_repo_detail", {
      path: "/Users/dev/Github/myplaystore",
    });
    expect(
      await screen.findByRole("heading", { name: /git graph/i }),
    ).toBeTruthy();
    expect(screen.getByText("feat: initial")).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: /back/i }));
    expect(
      await screen.findByRole("heading", { name: "Discover" }),
    ).toBeTruthy();
  });

  it("loads ephemeral GitHub repos and clones a missing repo via Get", async () => {
    invokeMock.mockImplementation((cmd: string) => {
      if (cmd === "get_prefs") {
        return Promise.resolve({
          version: 1,
          root_path: "/Users/dev/Github/uminocelo",
          updated_at: "2026-12-22T15:30:00Z",
        });
      }
      if (cmd === "scan_library") {
        return Promise.resolve({
          root_path: "/Users/dev/Github/uminocelo",
          repos: [],
        });
      }
      if (cmd === "list_remote_repos") {
        return Promise.resolve({
          owner: "uminocelo",
          repos: [
            {
              name: "cloud-cli",
              full_name: "uminocelo/cloud-cli",
              description: "CLI helper",
              clone_url: "git@github.com:uminocelo/cloud-cli.git",
              html_url: "https://github.com/uminocelo/cloud-cli",
              is_private: false,
              already_cloned: false,
            },
          ],
        });
      }
      if (cmd === "clone_remote_repo") {
        return Promise.resolve({
          name: "cloud-cli",
          path: "/Users/dev/Github/uminocelo/cloud-cli",
        });
      }
      return Promise.reject(new Error(`Unexpected command: ${cmd}`));
    });

    render(App);

    await fireEvent.click(
      await screen.findByRole("button", { name: /available \(github\)/i }),
    );

    expect(
      await screen.findByRole("heading", { name: "cloud-cli" }),
    ).toBeTruthy();

    await fireEvent.click(screen.getByRole("button", { name: /^get$/i }));
    expect(invokeMock).toHaveBeenCalledWith("clone_remote_repo", {
      clone_url: "git@github.com:uminocelo/cloud-cli.git",
      name: "cloud-cli",
    });
  });
});
