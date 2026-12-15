/**
 * Where an arrow pressed on `from` leads in a grid of buttons (`role="row"`
 * lines, one button per cell): up and down from line to line in the same
 * column, left and right within a line, stopping at the edges. From outside
 * the grid, down leads to column `entry` of the first line.
 *
 * Home and End lead to the first and last lines, from within the grid only.
 *
 * `null`: above the first line. `undefined`: the key is not for the grid.
 */
export function gridTarget(
  grid: HTMLElement | null,
  from: Element | null,
  key: string,
  entry: number,
): HTMLElement | null | undefined {
  const rows = [...(grid?.querySelectorAll<HTMLElement>('[role="row"]') ?? [])];
  const cells = (row: HTMLElement | undefined) => [
    ...(row?.querySelectorAll<HTMLElement>("button") ?? []),
  ];
  const at = rows.findIndex((row) => row.contains(from));
  const here = cells(rows[at]);
  const column = here.findIndex((button) => button === from);

  switch (key) {
    case "ArrowDown":
      if (at < 0) return cells(rows[0])[entry];
      return cells(rows[Math.min(at + 1, rows.length - 1)])[column];
    case "ArrowUp":
      return at <= 0 ? null : cells(rows[at - 1])[column];
    case "ArrowLeft":
      return at < 0 ? undefined : here[Math.max(column - 1, 0)];
    case "ArrowRight":
      return at < 0 ? undefined : here[Math.min(column + 1, here.length - 1)];
    case "Home":
      return at < 0 ? undefined : cells(rows[0])[column];
    case "End":
      return at < 0 ? undefined : cells(rows[rows.length - 1])[column];
    default:
      return undefined;
  }
}
