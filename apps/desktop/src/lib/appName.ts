/**
 * Name to show for a saved application while it plays no sound (the engine
 * names only those that do): the file name of its executable, without the
 * extension, taken from its identifier (the executable's path, lowercased).
 * Falls back to the whole identifier.
 */
export function appNameFromId(id: string): string {
  const trimmed = id.trim().replace(/[\\/]+$/, "");
  const file = trimmed.split(/[\\/]/).pop() ?? trimmed;
  const dot = file.lastIndexOf(".");
  const stem = dot > 0 ? file.slice(0, dot) : file;
  return stem || trimmed || id;
}
