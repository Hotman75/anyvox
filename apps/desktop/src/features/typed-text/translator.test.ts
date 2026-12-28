import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import type { TypedTranslation } from "../../ipc/types";
import { calls, invokeMock } from "../../test/tauri";
import { PAUSE_MS, QUOTA_WAIT_MS, TypedTranslator } from "./translator";

const sent = () => calls("translate_typed_text").map((args) => (args as { text: string }).text);
const pass = (ms: number) => vi.advanceTimersByTimeAsync(ms);

function answer(make: (text: string) => TypedTranslation, delay = 0) {
  invokeMock.mockImplementation((_, args) => {
    const { text } = args as { text: string };
    return new Promise((resolve) => setTimeout(() => resolve(make(text)), delay));
  });
}
const translated = (text: string): TypedTranslation => ({
  status: "translated",
  text: `[${text}]`,
});

describe("TypedTranslator", () => {
  let typed: TypedTranslator;
  let close: () => void;

  beforeEach(() => {
    vi.useFakeTimers();
    answer(translated);
    typed = new TypedTranslator();
    close = typed.subscribe(() => {});
    typed.setLanguages("fr>en");
  });
  afterEach(() => vi.useRealTimers());

  it("translates once the typing pauses", async () => {
    typed.type("mo");
    await pass(PAUSE_MS - 1);
    typed.type("mot");
    await pass(PAUSE_MS - 1);
    expect(sent()).toEqual([]);
    await pass(2);
    expect(sent()).toEqual(["mot"]);
    expect(typed.current()).toEqual({
      text: "mot",
      translation: "[mot]",
      pending: false,
      error: null,
      asked: false,
    });
  });

  it("does not wait after Enter, nor send the same text twice", async () => {
    typed.type("mot");
    typed.submit();
    await pass(1);
    expect(sent()).toEqual(["mot"]);
    typed.submit();
    typed.type("mot ");
    await pass(PAUSE_MS * 2);
    expect(sent()).toEqual(["mot"]);
  });

  it("shows only the answer to the text on screen, one request at a time", async () => {
    answer(translated, 1_000);
    typed.type("un");
    await pass(PAUSE_MS);
    typed.type("deux");
    await pass(PAUSE_MS);
    expect(sent()).toEqual(["un"]);
    await pass(400);
    expect(typed.current().translation).toBe("");
    await pass(2_000);
    expect(sent()).toEqual(["un", "deux"]);
    expect(typed.current().translation).toBe("[deux]");
  });

  it("remembers a text typed again", async () => {
    for (const text of ["un", "deux", "un"]) {
      typed.type(text);
      await pass(PAUSE_MS + 1);
    }
    expect(sent()).toEqual(["un", "deux"]);
    expect(typed.current().translation).toBe("[un]");
  });

  it("keeps within 15 requests a minute, whatever the pauses", async () => {
    for (let i = 0; i < 120; i++) {
      typed.type(`texte ${i}`);
      await pass(500);
    }
    expect(sent().length).toBeLessThanOrEqual(15);
    await pass(10_000);
    expect(typed.current().translation).toBe("[texte 119]");
  });

  it("waits as long as the service asks, then tries again on its own", async () => {
    answer(() => ({ status: "refused", code: "quota_exceeded", retryAfterMs: 4_000 }));
    typed.type("mot");
    await pass(PAUSE_MS + 1);
    expect(typed.current().error).toBe("quota_exceeded");
    answer(translated);
    typed.submit();
    await pass(3_900);
    expect(sent()).toHaveLength(1);
    await pass(200);
    expect(typed.current()).toMatchObject({ translation: "[mot]", error: null });
  });

  it("waits a while after a used up quota without a delay", async () => {
    answer(() => ({ status: "refused", code: "quota_exceeded", retryAfterMs: null }));
    typed.type("mot");
    await pass(QUOTA_WAIT_MS);
    expect(sent()).toHaveLength(1);
    await pass(PAUSE_MS + 1);
    expect(sent()).toHaveLength(2);
  });

  it("gives up after a few tries, until asked again", async () => {
    answer(() => ({ status: "refused", code: "quota_exceeded", retryAfterMs: 1_000 }));
    typed.type("mot");
    await pass(3_600_000);
    expect(sent()).toHaveLength(3);
    expect(typed.current()).toMatchObject({ pending: false, error: "quota_exceeded" });
    typed.submit();
    await pass(1);
    expect(sent()).toHaveLength(4);
  });

  it("forgets the wait with another key", async () => {
    answer(() => ({ status: "refused", code: "quota_exceeded", retryAfterMs: 60_000 }));
    typed.type("mot");
    await pass(PAUSE_MS + 1);
    answer(translated);
    typed.setKey("paid");
    await pass(PAUSE_MS + 1);
    expect(typed.current().translation).toBe("[mot]");
  });

  it("drops the refusal of another text", async () => {
    answer(() => ({ status: "refused", code: "text_refused", retryAfterMs: null }));
    typed.type("mot");
    await pass(PAUSE_MS + 1);
    typed.type("mots");
    expect(typed.current()).toMatchObject({ pending: true, error: null });
  });

  it("keeps the text of a closed field, and answers it once open again", async () => {
    typed.type("mot");
    close();
    await pass(1_000);
    expect(sent()).toEqual([]);
    typed.subscribe(() => {});
    await pass(PAUSE_MS + 1);
    expect(typed.current().translation).toBe("[mot]");
  });

  it("leaves other refusals to the user", async () => {
    answer(() => ({ status: "refused", code: "text_refused", retryAfterMs: null }));
    typed.type("mot");
    await pass(60_000);
    expect(sent()).toHaveLength(1);
    expect(typed.current()).toMatchObject({ pending: false, error: "text_refused" });
    typed.submit();
    await pass(1);
    expect(sent()).toHaveLength(2);
  });

  it("reports a failed command by its code", async () => {
    invokeMock.mockImplementation(() => Promise.reject("api_key_missing"));
    typed.type("mot");
    await pass(PAUSE_MS + 1);
    expect(typed.current().error).toBe("api_key_missing");
  });

  it("translates again when the languages change", async () => {
    typed.type("mot");
    await pass(PAUSE_MS + 1);
    typed.setLanguages("fr>ko");
    expect(typed.current().translation).toBe("");
    await pass(PAUSE_MS + 1);
    expect(sent()).toEqual(["mot", "mot"]);
  });

  it("sends nothing for an empty text, without languages or once closed", async () => {
    typed.type("  \n");
    await pass(1_000);
    typed.type("mot");
    typed.setLanguages("");
    await pass(1_000);
    typed.setLanguages("fr>en");
    close();
    await pass(1_000);
    expect(sent()).toEqual([]);
  });
});
