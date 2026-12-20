import { getImage } from "astro:assets";

/** Images of the guides, in docs/images/, next to the files that GitHub shows. */
const FILES = import.meta.glob<{ default: ImageMetadata }>(
  "../../../docs/images/*.{png,jpg,webp}",
  {
    eager: true,
  },
);

const PLACEHOLDER = /<img __ASTRO_IMAGE_="([^"]*)">/g;

const unescape = (text: string) =>
  text
    .replace(/&quot;/g, '"')
    .replace(/&#39;/g, "'")
    .replace(/&lt;/g, "<")
    .replace(/&gt;/g, ">")
    .replace(/&amp;/g, "&");
const escape = (text: string) =>
  text
    .replace(/&/g, "&amp;")
    .replace(/"/g, "&quot;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;");

async function image(placeholder: string): Promise<string> {
  const { src, alt } = JSON.parse(unescape(placeholder)) as {
    src: string;
    alt: string;
  };
  const name = src.split("/").pop();
  const file = Object.entries(FILES).find(([path]) =>
    path.endsWith(`/images/${name}`),
  )?.[1];
  if (!file) throw new Error(`Guide image not found: ${src}`);
  const { src: url, attributes } = await getImage({
    src: file.default,
    format: "webp",
  });
  return `<img src="${url}" width="${attributes.width}" height="${attributes.height}" alt="${escape(alt)}" loading="lazy" decoding="async">`;
}

/** The rendered Markdown leaves a placeholder for each image: the site makes them WebP. */
export async function withImages(html: string): Promise<string> {
  const found = [...html.matchAll(PLACEHOLDER)];
  const images = await Promise.all(
    found.map(([, placeholder = ""]) => image(placeholder)),
  );
  let index = 0;
  return html.replace(PLACEHOLDER, () => images[index++] ?? "");
}
