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

describe("App initial prefs state", () => {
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
});
