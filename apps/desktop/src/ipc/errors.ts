import en from "../i18n/locales/en.json";
import type { ErrorCode } from "./types";

const KNOWN = new Set(Object.keys(en.errors));

/**
 * Error code carried by a rejected command. Commands fail with a code only;
 * anything else (e.g. Tauri's own text errors) becomes `unknown`.
 */
export function errorCode(error: unknown): ErrorCode {
  return typeof error === "string" && KNOWN.has(error) ? error : "unknown";
}
