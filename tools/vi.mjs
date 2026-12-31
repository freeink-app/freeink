// Makes the Vietnamese pages in vi/ from the English ones: run `node tools/vi.mjs` after every change
// of an HTML file. Text comes from `data-vi`, the text of pictures from `data-vi-alt`, and the title
// and the description from the `body`. tests/site.cjs fails while a page is missing or out of date.
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const ROOT = fileURLToPath(new URL('..', import.meta.url));
const SITE = 'https://freeink.huythedev.com/';
const LABELS = {
  'Primary navigation': 'Điều hướng chính',
  'Open navigation': 'Mở menu',
  'Website language': 'Ngôn ngữ',
  'On this page': 'Trong trang này',
  'FreeInk home': 'Trang chủ FreeInk',
  Highlights: 'Điểm nổi bật',
};

/** Replaces something that must be there. */
function swap(text, from, to) {
  if (text.search(from) < 0) throw new Error(`not found: ${from}`);
  return text.replace(from, to);
}

export function translate(name, english) {
  const page = name === 'index.html' ? '' : name;
  const [, title] = english.match(/ data-title-vi="([^"]*)"/);
  const [, description] = english.match(/ data-description-vi="([^"]*)"/);
  let text = english.replace(/(<(\w+)\b[^<>]*?) data-vi="([^"]*)"([^<>]*>)[^<]*(?=<\/\2>)/g, '$1$4$3');
  text = text.replace(/ alt="[^"]*" data-vi-alt="([^"]*)"/g, ' alt="$1"');
  if (/ data-vi/.test(text)) throw new Error(`${name}: data-vi belongs on an element with only text`);
  text = text.replace(/ data-(title|description)-vi="[^"]*"/g, '');
  text = text.replace(/ aria-label="([^"]*)"/g, (all, label) => LABELS[label] ? ` aria-label="${LABELS[label]}"` : all);
  text = swap(text, '<html lang="en">', '<html lang="vi">');
  text = swap(text, /<title>.*<\/title>/, `<title>${title}</title>`);
  text = swap(text, /(og:title" content=")[^"]*/, `$1${title}`);
  text = text.replace(/((?:name|property)="(?:og:)?description" content=")[^"]*/g, `$1${description}`);
  text = swap(text, `<link rel="canonical" href="${SITE}${page}">`, `<link rel="canonical" href="${SITE}vi/${page}">`);
  text = swap(text, `og:url" content="${SITE}${page}"`, `og:url" content="${SITE}vi/${page}"`);
  text = text.replace(/("application\/ld\+json">)(.*)(<\/script>)/, (all, start, json, end) =>
    start + JSON.stringify({ ...JSON.parse(json), description, url: `${SITE}vi/${page}`, inLanguage: 'vi' }) + end);
  // The other language is one folder up, like all other files. Links to pages stay in this folder.
  text = swap(text, /<a class="lang-btn is-active" href="[^"]*"([^>]*?) aria-current="true"/, `<a class="lang-btn" href="../${page}"$1`);
  text = swap(text, /<a class="lang-btn" href="vi\/[^"]*"/, `<a class="lang-btn is-active" href="${page || './'}" aria-current="true"`);
  text = text.replace(/ (src|href)="((?:assets\/|[\w-]+\.(?:js|css|json))[^"]*)"/g, ' $1="../$2"');
  return text.replace(/(assets\/tour\/\w+)-en\.webp/g, '$1-vi.webp').replaceAll('freeink-editor.png', 'freeink-editor-vi.png');
}

/** The names of all pages, with what they and their Vietnamese copies hold. */
export const pages = () => readdirSync(ROOT).filter(name => name.endsWith('.html') && name !== '404.html').map(name => {
  const english = readFileSync(ROOT + name, 'utf8');
  return { name, english, vietnamese: translate(name, english) };
});

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  mkdirSync(`${ROOT}vi`, { recursive: true });
  for (const { name, vietnamese } of pages()) writeFileSync(`${ROOT}vi/${name}`, vietnamese);
}
