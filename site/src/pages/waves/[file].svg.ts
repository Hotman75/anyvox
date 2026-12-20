import type { APIRoute } from "astro";
import { WAVES, type WaveName } from "../../waves/presets";
import { waveFile, waveSvg } from "../../waves/svg";

export function getStaticPaths() {
  const names = Object.keys(WAVES) as WaveName[];
  return names.map((name) => ({ params: { file: waveFile(name) }, props: { name } }));
}

export const GET: APIRoute<{ name: WaveName }> = ({ props }) =>
  new Response(waveSvg(props.name), { headers: { "Content-Type": "image/svg+xml" } });
