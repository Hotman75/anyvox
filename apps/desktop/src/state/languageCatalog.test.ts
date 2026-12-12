import { afterEach, describe, expect, it } from "vitest";
import { EMBEDDED_CATALOG } from "../lib/languageCatalog";
import { invokeMock, listenMock } from "../test/tauri";
import { currentCatalog, loadLanguageCatalog, resetLanguageCatalog } from "./languageCatalog";

const served = {
  retrieved: "2027-01-03",
  origin: "cache",
  languages: ["fr", "eo"],
  aliases: {},
  regions: { fr: "FR" },
};

describe("language catalog", () => {
  afterEach(resetLanguageCatalog);

  it("uses the shell's catalog", async () => {
    invokeMock.mockResolvedValue(served);
    await loadLanguageCatalog();
    expect(invokeMock).toHaveBeenCalledWith("language_catalog");
    expect(currentCatalog().languages).toEqual(["fr", "eo"]);
  });

  it("keeps the shipped copy when the shell has none or fails", async () => {
    invokeMock.mockResolvedValue(null);
    await loadLanguageCatalog();
    expect(currentCatalog()).toBe(EMBEDDED_CATALOG);
    resetLanguageCatalog();
    invokeMock.mockRejectedValue("engine_stopped");
    await loadLanguageCatalog();
    expect(currentCatalog()).toBe(EMBEDDED_CATALOG);
    resetLanguageCatalog();
    invokeMock.mockResolvedValue({ languages: "fr" });
    await loadLanguageCatalog();
    expect(currentCatalog()).toBe(EMBEDDED_CATALOG);
  });

  it("follows the catalog the shell adopts later", async () => {
    let push: ((e: { payload: unknown }) => void) | undefined;
    listenMock.mockImplementation((_channel, handler) => {
      push = handler as typeof push;
      return Promise.resolve(() => {});
    });
    invokeMock.mockResolvedValue(null);
    await loadLanguageCatalog();
    expect(listenMock.mock.calls[0]?.[0]).toBe("languages:catalog");
    push?.({ payload: { ...served, origin: "download", languages: ["de"] } });
    expect(currentCatalog().languages).toEqual(["de"]);
  });
});
