/* The charts of performance.html. Every number comes from performance.json, which bench/run.mjs in
   the main branch writes; a new version in that file shows up everywhere by itself. */
(async () => {
'use strict';
const vi = () => document.documentElement.lang === 'vi';
const say = (en, viet) => vi() ? viet : en;
const make = (tag, props = {}, ...children) => {
  const node = Object.assign(document.createElement(tag), props);
  node.append(...children);
  return node;
};
const draw = (tag, attributes, ...children) => {
  const node = document.createElementNS('http://www.w3.org/2000/svg', tag);
  for (const [name, value] of Object.entries(attributes)) node.setAttribute(name, value);
  node.append(...children);
  return node;
};

/* What was measured: English, Vietnamese, and what the sizes of it count. */
const STROKES = ['strokes on the page', 'nét trên trang'], PAGES = ['pages', 'trang'], NOTES = ['notes', 'ghi chú'];
const METRICS = {
  start: ['Launch until your note appears', 'Mở ứng dụng đến khi hiện ghi chú', PAGES],
  memory: ['RAM usage', 'Lượng RAM sử dụng', PAGES],
  memory_peak: ['Peak RAM during startup', 'RAM cao nhất lúc khởi động', PAGES],
  idle_cpu: ['Idle CPU usage', 'CPU khi để yên', PAGES],
  pen_move: ['Drawing ink under the pen', 'Vẽ nét theo đầu bút', STROKES],
  pen_move_p95: ['Drawing ink (slowest 5%)', 'Vẽ nét (5% chậm nhất)', STROKES],
  pen_up: ['Lifting the pen', 'Nhấc bút', STROKES],
  erase_strokes: ['Erasing whole strokes', 'Tẩy cả nét', STROKES],
  erase_parts: ['Erasing parts of strokes', 'Tẩy từng phần nét', STROKES],
  undo: ['Undo', 'Hoàn tác', STROKES],
  redo: ['Redo', 'Làm lại', STROKES],
  lasso_select: ['Lasso selection', 'Khoanh chọn', STROKES],
  lasso_move: ['Dragging a selection', 'Kéo vùng chọn', STROKES],
  lasso_drop: ['Dropping a selection', 'Thả vùng chọn', STROKES],
  open_page: ['Switching to another note', 'Chuyển sang ghi chú khác', STROKES],
  scroll_p95: ['Scrolling (slowest 5%)', 'Cuộn trang (5% chậm nhất)', STROKES],
  scroll_worst: ['Scrolling (worst frame)', 'Cuộn trang (khung hình chậm nhất)', STROKES],
  scroll_late: ['Late frames while scrolling', 'Khung hình bị trễ khi cuộn', STROKES],
  zoom_sharp: ['Sharpening after zoom', 'Sắc nét lại sau khi phóng to', STROKES],
  live_scroll_fps: ['Frames per second (FPS), scrolling', 'Số khung hình/giây (FPS) khi cuộn'],
  live_scroll_p99: ['Slowest 1% of frames, scrolling', '1% khung hình chậm nhất khi cuộn'],
  live_write_fps: ['Frames per second (FPS), writing', 'Số khung hình/giây (FPS) khi viết'],
  live_write_p99: ['Slowest 1% of frames, writing', '1% khung hình chậm nhất khi viết'],
  pages_open: ['Opening library (one long note)', 'Mở thư viện (một ghi chú dài)', PAGES],
  pages_save: ['Saving one stroke (one long note)', 'Lưu một nét mới (một ghi chú dài)', PAGES],
  pages_size: ['Disk size (one long note)', 'Dung lượng trên đĩa (một ghi chú dài)', PAGES],
  notes_open: ['Opening library (many notes)', 'Mở thư viện (nhiều ghi chú)', NOTES],
  notes_save: ['Saving one stroke (many notes)', 'Lưu một nét mới (nhiều ghi chú)', NOTES],
  notes_size: ['Disk size (many notes)', 'Dung lượng trên đĩa (nhiều ghi chú)', NOTES],
  note_open: ['Opening a .freeink file', 'Mở file .freeink', PAGES],
  note_save: ['Saving a .freeink file', 'Ghi file .freeink', PAGES],
  backup: ['Backing up all notes to one file', 'Sao lưu mọi ghi chú vào một file', PAGES],
  restore: ['Restoring that backup', 'Khôi phục bản sao lưu', PAGES],
  daily_backup: ['Automatic daily backup', 'Tự động sao lưu hằng ngày', PAGES],
  recovery: ['Recovering a damaged library', 'Khôi phục thư viện bị hỏng', PAGES],
  pdf_open: ['Opening a PDF', 'Mở file PDF', PAGES],
  pdf_open_blocked: ['Longest freeze while opening PDF', 'Khoảng khựng lâu nhất khi mở PDF', PAGES],
  pdf_scroll_p95: ['Scrolling a PDF (slowest 5%)', 'Cuộn PDF (5% chậm nhất)', PAGES],
  pdf_text: ['Text still selectable after export', 'Chữ vẫn bôi đen được sau khi xuất', PAGES],
  pdf_export_short_size: ['Exported PDF size (original: 2.2 MB)', 'Dung lượng PDF xuất ra (gốc 2,2 MB)', PAGES],
  pdf_export_short: ['Exporting an annotated PDF', 'Xuất PDF đã ghi chú', PAGES],
  ink_export: ['Exporting 12,500 strokes to PDF', 'Xuất 12.500 nét ra PDF', PAGES],
  ink_export_size: ['Size of that exported PDF', 'Dung lượng file PDF đó', PAGES],
  word_open: ['Opening a Word file', 'Mở file Word', PAGES],
  word_save: ['Saving a Word file', 'Lưu file Word'],
};
/* Plain-language labels for the overview charts at the top. */
const EASY = {
  pen_move: ['Writing', 'Viết', 'ink follows your pen', 'nét bám theo đầu bút'],
  erase_strokes: ['Erasing strokes', 'Tẩy cả nét', 'on a full page', 'trên trang đã viết đầy'],
  scroll_p95: ['Scrolling', 'Cuộn trang', 'through a full note', 'trong ghi chú đã viết đầy'],
  open_page: ['Switching notes', 'Chuyển ghi chú', 'to a full page', 'sang trang đã viết đầy'],
  start: ['Launching the app', 'Mở ứng dụng', 'with a 200-page note', 'với ghi chú 200 trang'],
  pdf_open: ['Opening a PDF', 'Mở file PDF', '15 pages', '15 trang'],
  pages_save: ['Saving a stroke', 'Lưu nét vừa viết', 'in a 200-page note', 'trong ghi chú 200 trang'],
  undo: ['Undo', 'Hoàn tác', 'on a full page', 'trên trang đã viết đầy'],
  ink_export: ['Exporting a PDF', 'Xuất file PDF', 'from 50 inked pages', 'từ 50 trang viết tay'],
  memory: ['RAM usage', 'Lượng RAM sử dụng', 'with a 200-page note', 'với ghi chú 200 trang'],
  notes_open: ['Opening all notes', 'Mở toàn bộ ghi chú'],
};
const MORE_IS_BETTER = new Set(['live_scroll_fps', 'live_write_fps', 'pdf_text']);
const TRENDS = {
  windows: ['Windows download', 'File tải cho Windows'],
  mac: ['Mac download', 'File tải cho Mac'],
  packages: ['Third-party packages in source', 'Gói phụ thuộc bên thứ ba'],
};
const COMPARED = 'start:200 memory:200 pen_move_p95:400 undo:1600 erase_parts:1600 lasso_drop:1600 open_page:1600 scroll_p95:400 zoom_sharp:400 pages_open:200 pages_save:200 notes_save:200 note_open:50 ink_export:50 ink_export_size:50 pdf_open:15 pdf_text:15 word_open:'.split(' ');

const load = async () => {
  const answer = await fetch('performance.json');
  if (!answer.ok) throw new Error(answer.status);
  return answer.json();
};
let data;
try { data = await load(); } catch {
  const fail = () => document.querySelectorAll('[data-races],[data-bars],[data-growth],[data-trend],[data-compare]').forEach(node =>
    node.replaceChildren(make('p', {className: 'chart-note', textContent: say('Couldn’t load the benchmark results. Refresh the page to try again.', 'Không tải được dữ liệu đo. Hãy tải lại trang để thử lại.')})));
  fail();
  document.addEventListener('languagechange', fail);
  return;
}

const parts = version => version.split('.').map(Number);
const later = (a, b) => parts(a).map((n, i) => n - parts(b)[i]).find(Boolean) || 0;
const versions = Object.keys(data.results).sort(later);
const kind = version => data.releases.find(r => r.version === version).web ? 'web' : 'native';
const lastWeb = versions.findLast(v => kind(v) === 'web'), latest = versions.at(-1);
const chosen = [lastWeb, latest];

const middle = list => { const s = [...list].sort((a, b) => a - b), half = s.length >> 1; return s.length % 2 ? s[half] : (s[half - 1] + s[half]) / 2; };
/* A Word file has as many pages as a version makes of it, so its size says nothing: any will do. */
const rounds = (version, id, x) => {
  const all = data.results[version]?.[id];
  return all && (all[x] ?? (METRICS[id]?.[2] && x !== '' ? undefined : Object.values(all)[0]));
};
const value = (...at) => { const all = rounds(...at); return all && middle(all); };
const number = (n, digits) => new Intl.NumberFormat(vi() ? 'vi' : 'en', {maximumFractionDigits: digits}).format(n);
const show = (n, unit) => {
  if (unit === 'ms' && n >= 1000) return number(n / 1000, 2) + ' s';
  return number(n, n >= 100 ? 0 : n >= 10 ? 1 : 2) + (unit === '%' ? '%' : unit ? ' ' + unit : '');
};
/* The measuring of the Electron versions is not finer than this. */
const shown = (version, id, x) => {
  const n = value(version, id, x), unit = data.units[id];
  return unit === 'ms' && n < 1 && kind(version) === 'web' ? '< 1 ms' : show(n, unit);
};
/* Seconds are easier to imagine than milliseconds. */
const easy = (n, unit) => unit === 'ms' ? `${new Intl.NumberFormat(vi() ? 'vi' : 'en', {maximumSignificantDigits: n < 1000 ? 1 + (n >= 100) : 2}).format(n / 1000)} ${say('s', 'giây')}` : show(n, unit);
const sizes = id => id === 'word_open' ? [''] : [...new Set(versions.flatMap(v => Object.keys(data.results[v][id] ?? {})))].map(Number).sort((a, b) => a - b);
const name = id => say(...METRICS[id]);
const sized = (id, x) => { const of = METRICS[id][2]; return of && x !== '' ? `${number(x)} ${+x === 1 ? say(of[0].replace(/s$/, ''), of[1]) : say(...of)}` : ''; };

/* Buttons of which one is on. */
function choices(label, list, now, pick) {
  const group = make('div', {className: 'choices', role: 'group', ariaLabel: label});
  for (const [id, text] of list) {
    const button = make('button', {type: 'button', textContent: text, onclick: () => pick(id)});
    button.setAttribute('aria-pressed', String(id === now));
    button.dataset.pick = id;
    group.append(button);
  }
  return group;
}
/* Draws a figure again and leaves the keyboard where it was. */
function redraw(node, children) {
  const group = document.activeElement?.closest('.choices'), at = node.contains(group) && document.activeElement.dataset.pick;
  const index = group ? [...node.querySelectorAll('.choices')].indexOf(group) : -1;
  node.replaceChildren(...children);
  if (at) node.querySelectorAll('.choices')[index]?.querySelector(`[data-pick="${at}"]`)?.focus();
}
const legend = list => make('p', {className: 'legend'}, ...list.map(([style, text]) => make('span', {}, make('i', {className: style}), text)));
const eras = () => [say('Before', 'Trước đây'), say('Now', 'Bây giờ')];
const kinds = () => legend([['web', say('Electron', 'Bản Electron')], ['native', say('Rust', 'Bản Rust')]]);

/* One bar for each version. */
document.querySelectorAll('[data-bars]').forEach(node => {
  const plain = 'plain' in node.dataset, at = Object.fromEntries(node.dataset.bars.split(' ').map(entry => entry.split(':')));
  const ids = Object.keys(at), title = id => plain ? say(...EASY[id]) : name(id);
  let id = ids[0], x = node.dataset.size;
  const render = () => {
    const all = plain ? [at[id]] : sizes(id);
    if (!all.map(String).includes(String(x))) x = all.at(-1);
    const unit = data.units[id], most = Math.max(...versions.map(v => Math.max(...rounds(v, id, x) ?? [0]))) || 1;
    const rows = versions.map(version => {
      const list = rounds(version, id, x), why = data.failed[version]?.[id];
      const row = make('tr', {className: kind(version)}, make('th', {scope: 'row', textContent: version}));
      if (!list) {
        row.append(make('td', {colSpan: 2, className: 'missing', textContent: why ? say('Fails', 'Bị lỗi') : say('No result', 'Không có số đo')}));
        return row;
      }
      const bar = make('i', {}), span = make('s', {}), low = Math.min(...list), high = Math.max(...list);
      bar.style.width = `${middle(list) / most * 100}%`;
      span.style.cssText = `left:${low / most * 100}%;width:${(high - low) / most * 100}%`;
      row.append(make('td', {}, make('span', {className: 'bar'}, bar, ...list.length > 1 && !plain ? [span] : [])), make('td', {textContent: plain ? easy(value(version, id, x), unit) : shown(version, id, x)}));
      row.title = list.length > 1 ? `${say('Rounds', 'Các lượt đo')}: ${list.map(n => show(n, unit)).join(' · ')}` : '';
      return row;
    });
    const better = MORE_IS_BETTER.has(id) ? say('Longer is better.', 'Thanh dài hơn là tốt hơn.') : say('Shorter is better.', 'Thanh ngắn hơn là tốt hơn.');
    redraw(node, [
      ...ids.length > 1 ? [choices(say('Measurement', 'Số đo'), ids.map(i => [i, title(i)]), id, next => { id = next; render(); })] : [],
      make('div', {className: 'chart-head'}, make('h3', {textContent: plain ? `${title(id)}, ${say(EASY[id][2], EASY[id][3])}` : name(id)}), plain ? '' : kinds()),
      ...all.length > 1 ? [choices(say('Size', 'Cỡ'), all.map(n => [n, sized(id, n)]), +x, next => { x = next; render(); })] : [],
      make('table', {className: 'bars', ariaLabel: name(id)}, make('tbody', {}, ...rows)),
      make('p', {className: 'chart-note', textContent: `${better} ${all.length === 1 && !plain ? sized(id, all[0]) : ''}`}),
    ]);
  };
  render();
  document.addEventListener('languagechange', render);
});

/* A chart of lines that a pointer, a finger or the arrow keys read. Each line is {style, label, points: [x, y]}. */
function lines(series, {unit, write = show, ticks, tick, label, tell}) {
  const W = innerWidth < 640 ? 330 : 620, H = 270, left = 58, right = 14, top = 14, bottom = 34;
  const xs = series.flatMap(s => s.points.map(p => p[0])), low = Math.min(...xs), high = Math.max(...xs);
  const most = Math.max(...series.flatMap(s => s.points.map(p => p[1]))), power = 10 ** Math.floor(Math.log10(most / 4 || 1));
  const step = [1, 2, 2.5, 5, 10].map(n => n * power).find(n => most / n <= 4), roof = Math.ceil(most / step) * step;
  const px = x => left + (x - low) / (high - low || 1) * (W - left - right), py = y => H - bottom - y / roof * (H - top - bottom);
  const svg = draw('svg', {viewBox: `0 0 ${W} ${H}`, class: 'lines', role: 'img', tabindex: 0, 'aria-label': label});
  for (let y = 0; y <= roof + step / 2; y += step) svg.append(
    draw('line', {x1: left, x2: W - right, y1: py(y), y2: py(y), class: 'grid'}),
    draw('text', {x: left - 9, y: py(y) + 4, 'text-anchor': 'end'}, write(y, unit)));
  ticks.forEach(x => svg.append(draw('text', {x: px(x), y: H - 10, 'text-anchor': x === high ? 'end' : x === low ? 'start' : 'middle'}, tick(x))));
  const cross = draw('line', {y1: top, y2: H - bottom, class: 'cross'});
  svg.append(cross);
  for (const {style, points} of series) {
    svg.append(draw('polyline', {points: points.map(([x, y]) => `${px(x)},${py(y)}`).join(' '), class: style}));
    if (points.length < 12) points.forEach(([x, y]) => svg.append(draw('circle', {cx: px(x), cy: py(y), r: 4.5, class: style})));
  }
  const dots = series.map(s => draw('circle', {r: 5.5, class: s.style + ' now'}));
  svg.append(...dots);
  const tip = make('div', {className: 'tip', hidden: true}), stops = [...new Set(xs)].sort((a, b) => a - b);
  let at = stops.length - 1;
  const mark = index => {
    at = Math.max(0, Math.min(stops.length - 1, index));
    const x = stops[at];
    cross.setAttribute('x1', px(x)); cross.setAttribute('x2', px(x));
    series.forEach((s, i) => {
      const point = s.points.find(p => p[0] === x);
      dots[i].style.display = point ? '' : 'none';
      if (point) { dots[i].setAttribute('cx', px(x)); dots[i].setAttribute('cy', py(point[1])); }
    });
    tip.replaceChildren(make('strong', {textContent: tell(x)}), ...series.flatMap(s => {
      const point = s.points.find(p => p[0] === x);
      return point ? [make('span', {}, make('i', {className: s.style}), `${s.label}: ${write(point[1], unit)}`)] : [];
    }));
    tip.style.left = `${px(x) / W * 100}%`;
    tip.classList.toggle('flip', px(x) > W * .55);
    tip.hidden = false;
    svg.classList.add('reading');
  };
  const hide = () => { tip.hidden = true; svg.classList.remove('reading'); };
  svg.addEventListener('pointermove', event => {
    const box = svg.getBoundingClientRect(), x = (event.clientX - box.left) / box.width * W;
    mark(stops.reduce((best, stop, i) => Math.abs(px(stop) - x) < Math.abs(px(stops[best]) - x) ? i : best, 0));
  });
  svg.addEventListener('pointerdown', event => event.pointerType !== 'mouse' && svg.dispatchEvent(new PointerEvent('pointermove', event)));
  svg.addEventListener('pointerleave', hide);
  svg.addEventListener('focus', () => svg.matches(':focus-visible') && mark(at));
  svg.addEventListener('blur', hide);
  svg.addEventListener('keydown', event => {
    const move = {ArrowLeft: -1, ArrowRight: 1}[event.key];
    if (move) { event.preventDefault(); mark(at + move); }
  });
  tip.ariaLive = 'polite';
  return make('div', {className: 'plot'}, svg, tip);
}

/* The two versions that the table and the curves compare. */
function pickers() {
  return make('div', {className: 'pickers'}, ...chosen.map((now, i) => {
    const select = make('select', {ariaLabel: i ? say('Second version', 'Phiên bản thứ hai') : say('First version', 'Phiên bản thứ nhất')},
      ...versions.map(v => make('option', {value: v, textContent: `${v} · ${kind(v) === 'web' ? 'Electron' : 'Rust'}`, selected: v === now})));
    select.onchange = () => { chosen[i] = select.value; compared.forEach(render => render(select)); };
    return make('label', {}, make('i', {className: i ? 'second' : 'first'}), select);
  }));
}
const compared = [];
function follow(node, render) {
  const again = from => {
    const index = [...node.querySelectorAll('select')].indexOf(from);
    render();
    if (index >= 0) node.querySelectorAll('select')[index].focus();
  };
  render();
  compared.push(again);
  document.addEventListener('languagechange', render);
}

function change(id, a, b) {
  if (a === undefined || b === undefined) return ['', ''];
  const unit = data.units[id], up = MORE_IS_BETTER.has(id);
  if (unit === '%') return a === b ? ['', say('the same', 'như nhau')] : [(b > a) === up ? 'better' : 'worse', b > a ? say('more', 'nhiều hơn') : say('less', 'ít hơn')];
  if (unit === 'ms' && kind(chosen[0]) !== kind(chosen[1])) [a, b] = [Math.max(a, 1), Math.max(b, 1)];
  const times = b > a ? b / a : a / b;
  if (times < 1.1) return ['', say('about the same', 'gần như nhau')];
  const words = unit === 'MB' ? [['smaller', 'nhỏ hơn'], ['larger', 'lớn hơn']] : [['faster', 'nhanh hơn'], ['slower', 'chậm hơn']];
  const word = words[Number(b > a)];
  return [b < a ? 'better' : 'worse', say(`${number(times, 1)}× ${word[0]}`, `${word[1]} ${number(times, 1)} lần`)];
}
document.querySelectorAll('[data-compare]').forEach(node => follow(node, () => {
  const cell = (version, id, x) => {
    const n = value(version, id, x);
    return make('td', {textContent: n === undefined ? data.failed[version]?.[id] ? say('fails', 'bị lỗi') : '–' : shown(version, id, x)});
  };
  const rows = COMPARED.map(entry => {
    const [id, x] = entry.split(':'), [style, text] = change(id, ...chosen.map(v => value(v, id, x)));
    return make('tr', {}, make('th', {scope: 'row'}, name(id), make('small', {textContent: sized(id, x)})),
      cell(chosen[0], id, x), cell(chosen[1], id, x), make('td', {className: style, textContent: text}));
  });
  const head = make('tr', {}, ...[say('Measurement', 'Số đo'), ...chosen, say('Change', 'Thay đổi')].map(textContent => make('th', {scope: 'col', textContent})));
  node.replaceChildren(pickers(), make('div', {className: 'table-wrap'}, make('table', {className: 'compare'}, make('thead', {}, head), make('tbody', {}, ...rows))));
}));

/* How a measurement grows with the size, for the two chosen versions. */
document.querySelectorAll('[data-growth]').forEach(node => {
  const plain = 'plain' in node.dataset, ids = node.dataset.growth.split(' ');
  const title = id => plain ? say(...EASY[id]) : name(id), pair = plain ? [lastWeb, latest] : chosen;
  let id = ids[0];
  const render = () => {
    const unit = data.units[id], all = sizes(id);
    const series = pair.map((version, i) => ({style: i ? 'second' : 'first', label: plain ? eras()[i] : version,
      points: all.map(x => [x, value(version, id, x)]).filter(p => p[1] !== undefined)})).filter(s => s.points.length);
    const table = make('table', {className: 'compare'},
      make('thead', {}, make('tr', {}, make('th', {scope: 'col', textContent: say(...METRICS[id][2])}), ...all.map(x => make('th', {scope: 'col', textContent: number(x)})))),
      make('tbody', {}, ...chosen.map(version => make('tr', {}, make('th', {scope: 'row', textContent: version}),
        ...all.map(x => { const n = value(version, id, x); return make('td', {textContent: n === undefined ? '–' : shown(version, id, x)}); })))));
    redraw(node, [
      choices(say('Measurement', 'Số đo'), ids.map(i => [i, title(i)]), id, next => { id = next; render(); }),
      make('div', {className: 'chart-head'}, make('h3', {textContent: title(id)}), plain ? legend(eras().map((era, i) => [i ? 'second' : 'first', era])) : pickers()),
      ...series.length ? [lines(series, {unit, write: plain ? easy : show, ticks: all.filter((x, i) => !i || (x - all[i - 1]) / all.at(-1) > (innerWidth < 640 ? .08 : .04)), tick: x => x === all.at(-1) ? sized(id, x) : number(x), label: name(id), tell: x => sized(id, x)})] : [],
      ...plain ? [] : [make('div', {className: 'table-wrap'}, table)],
    ]);
  };
  follow(node, render);
});

/* Every release: how big, and from how many parts. */
document.querySelectorAll('[data-trend]').forEach(node => {
  let id = 'windows';
  const render = () => {
    const list = data.releases, unit = id === 'packages' ? '' : 'MB', of = r => r[id] && (unit ? r[id] / 1e6 : r[id]);
    const series = ['web', 'native'].map(style => ({style, label: say(...TRENDS[id]),
      points: list.flatMap((r, i) => of(r) && r.web === (style === 'web') ? [[i, of(r)]] : [])}));
    const marks = list.flatMap((r, i) => ['0.2.0', '1.1.0', '1.5.0', list.at(-1).version].includes(r.version) ? [i] : []);
    redraw(node, [
      choices(say('Measurement', 'Số đo'), Object.keys(TRENDS).map(i => [i, say(...TRENDS[i])]), id, next => { id = next; render(); }),
      make('div', {className: 'chart-head'}, make('h3', {textContent: say(...TRENDS[id])}), kinds()),
      lines(series, {unit, ticks: marks, tick: i => list[i].version, label: say(...TRENDS[id]),
        tell: i => `${list[i].version} · ${new Date(list[i].date).toLocaleDateString(vi() ? 'vi' : 'en-GB', {day: 'numeric', month: 'short', year: 'numeric', timeZone: 'UTC'})}`}),
      make('p', {className: 'chart-note', textContent: say('All releases, oldest first.', 'Mọi bản phát hành, từ cũ đến mới.')}),
    ]);
  };
  render();
  document.addEventListener('languagechange', render);
});

/* The races at the top: the last Electron version against the latest one, side by side for the same time. */
const RACE = 1;
const races = document.querySelector('[data-races]');
const seen = new IntersectionObserver(entries => entries.forEach(({isIntersecting, target}) => {
  if (isIntersecting) { target.classList.add('go'); seen.unobserve(target); }
}), {threshold: .4});
const race = () => {
  races.replaceChildren(...races.dataset.races.split(' ').filter(entry => [lastWeb, latest].every(v => rounds(v, ...entry.split(':')))).map(entry => {
    /* Like in the table, a time below 1 ms counts as 1 ms: the Electron versions could not be measured finer. */
    const [id, x] = entry.split(':'), times = [lastWeb, latest].map(v => Math.max(1, value(v, id, x))), least = Math.min(...times);
    const much = Math.max(...times) / least, many = number(much, much < 10 ? 1 : 0);
    const [en, viet] = times[1] < times[0] ? ['faster', 'Nhanh hơn'] : ['slower', 'Chậm hơn'];
    /* A tile is the time that the faster version needs: fewer tiles are better. */
    const tiles = times.map(n => Math.round(n / least)), step = RACE / Math.max(...tiles);
    return make('article', {className: 'race'},
      make('h2', {}, say(...EASY[id]), make('small', {textContent: say(EASY[id][2], EASY[id][3])})),
      make('p', {className: 'win'}, ...vi() ? [`${viet} `, make('strong', {textContent: `${many} lần`})] : [make('strong', {textContent: `${many}×`}), ` ${en}`]),
      make('dl', {}, ...times.map((n, i) => make('div', {className: i ? 'native' : 'web'},
        make('dt', {}, eras()[i], make('b', {textContent: (n === 1 ? '< ' : '') + easy(n, 'ms')})),
        make('dd', {}, make('span', {className: 'tiles', ariaHidden: 'true'}, ...Array.from({length: tiles[i]}, (_, at) => {
          const tile = make('i');
          tile.style.cssText = `animation-duration:${step}s;animation-delay:${step * at}s`;
          return tile;
        })))))));
  }));
  for (const card of races.children) seen.observe(card);
  document.querySelector('[data-versions]').textContent = say(`Before is version ${lastWeb}; now is ${latest}.`, `Bản cũ là ${lastWeb}; hiện tại là ${latest}.`);
};
race();
document.addEventListener('languagechange', race);
const machine = () => document.querySelectorAll('[data-machine]').forEach(node => {
  const m = data.machine;
  node.textContent = {chip: `${m.chip}, ${m.cores} ${say('cores', 'nhân')}`, memory: `${m.memory} GB`, system: m.system, rust: `Rust ${m.rust}`,
    measured: new Date(data.measured).toLocaleDateString(vi() ? 'vi' : 'en-GB', {day: 'numeric', month: 'long', year: 'numeric', timeZone: 'UTC'})}[node.dataset.machine];
});
machine();
document.addEventListener('languagechange', machine);
})();
