/** Micro-dollars in a dollar. */
const MICROS = 1_000_000;
/** Micro-dollars in a cent, the smallest amount shown. */
export const CENT = MICROS / 100;

/** `1,50 $` or `$1.50`, in `locale`: always two decimals, never grouped. */
export function formatUsd(micros: number, locale: string): string {
  return new Intl.NumberFormat(locale, {
    style: "currency",
    currency: "USD",
    currencyDisplay: "narrowSymbol",
    useGrouping: false,
  }).format(micros / MICROS);
}

/** Whether something was spent, yet less than the cent shown. */
export const isUnderOneCent = (micros: number): boolean => micros > 0 && micros < CENT;

/**
 * Micro-dollars of a typed amount: a point or a comma, two decimals at
 * most, with or without the dollar sign. `null` for none (empty or zero),
 * `undefined` if it is not an amount.
 */
export function parseUsd(text: string): number | null | undefined {
  const amount = text.replace(/[\s$]/g, "");
  if (amount === "") return null;
  if (!/^\d{1,6}([.,]\d{1,2})?$/.test(amount)) return undefined;
  return Math.round(Number(amount.replace(",", ".")) * 100) * CENT || null;
}
