import { render, screen, fireEvent } from "@testing-library/svelte";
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

    expect(await screen.findByText("MyPlaystore")).toBeTruthy();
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
});
