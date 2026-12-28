import { cleanup } from "@testing-library/react";
import { afterEach, vi } from "vitest";
import "../i18n";

// jsdom has no matchMedia nor canvas drawing.
Object.defineProperty(window, "matchMedia", {
  writable: true,
  value: (query: string) => ({
    matches: false,
    media: query,
    addEventListener: () => {},
    removeEventListener: () => {},
  }),
});
HTMLCanvasElement.prototype.getContext = () => null;

afterEach(() => {
  cleanup();
  vi.resetAllMocks();
});

// The Tauri bridge does not exist in tests: every call is a mock that the
// tests drive (see tauri.ts).
vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(() => Promise.resolve()),
  Channel: class {
    constructor(public onmessage: (message: unknown) => void = () => {}) {}
  },
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: vi.fn(() => Promise.resolve(() => {})) }));
vi.mock("@tauri-apps/api/dpi", () => ({
  LogicalSize: class {
    constructor(
      public width: number,
      public height: number,
    ) {}
  },
}));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    label: "main",
    minimize: vi.fn(),
    close: vi.fn(),
    setSize: vi.fn(() => Promise.resolve()),
  }),
}));
