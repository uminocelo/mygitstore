import { render, screen, fireEvent } from "@testing-library/svelte";
import { describe, it, expect, vi, beforeEach } from "vitest";
import RepoCardGrid from "./RepoCardGrid.svelte";
import App from "../App.svelte";

const invokeMock = vi.fn();

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (...args: unknown[]) => invokeMock(...args),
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
});

describe("App library scan and refresh", () => {
  beforeEach(() => {
    invokeMock.mockReset();
  });

  it("scans library on startup and updates cards when Refresh is clicked", async () => {
    invokeMock
      .mockResolvedValueOnce({
        version: 1,
        root_path: "/Users/dev/Github",
        updated_at: "2026-12-22T15:30:00Z",
      })
      .mockResolvedValueOnce({
        root_path: "/Users/dev/Github",
        repos: [
          { id: "/Users/dev/Github/myplaystore", name: "myplaystore", path: "/Users/dev/Github/myplaystore" },
        ],
      })
      .mockResolvedValueOnce({
        root_path: "/Users/dev/Github",
        repos: [
          { id: "/Users/dev/Github/myplaystore", name: "myplaystore", path: "/Users/dev/Github/myplaystore" },
          { id: "/Users/dev/Github/new-app", name: "new-app", path: "/Users/dev/Github/new-app" },
        ],
      });

    render(App);

    expect(await screen.findByRole("heading", { name: "myplaystore" })).toBeTruthy();
    expect(screen.queryByRole("heading", { name: "new-app" })).toBeNull();

    await fireEvent.click(screen.getByRole("button", { name: /refresh/i }));

    expect(await screen.findByRole("heading", { name: "new-app" })).toBeTruthy();
    expect(invokeMock).toHaveBeenCalledWith("scan_library", {});
  });

  it("shows an error alert when open_in_file_manager fails", async () => {
    invokeMock
      .mockResolvedValueOnce({
        version: 1,
        root_path: "/Users/dev/Github",
        updated_at: "2026-12-22T15:30:00Z",
      })
      .mockResolvedValueOnce({
        root_path: "/Users/dev/Github",
        repos: [
          {
            id: "/Users/dev/Github/deleted-repo",
            name: "deleted-repo",
            path: "/Users/dev/Github/deleted-repo",
          },
        ],
      })
      .mockRejectedValueOnce({
        error: {
          code: "path_missing",
          message: "Repository folder no longer exists.",
        },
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
});
