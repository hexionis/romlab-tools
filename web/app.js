// Sitenin bütün tarayıcı kodu. Araçları tanımaz: formu okur, WASM'e verir,
// dönen blokları çizer. Yeni araç eklemek bu dosyaya dokunmayı gerektirmez.
const page = JSON.parse(document.getElementById('page').textContent);
const T = page.t;
const $ = (s, root = document) => root.querySelector(s);
const MAX = 1024 * 1024;

function el(tag, attrs = {}, ...kids) {
  const n = document.createElement(tag);
  for (const [k, v] of Object.entries(attrs)) {
    if (k.startsWith('on')) n.addEventListener(k.slice(2), v);
    else if (v === true) n.setAttribute(k, '');
    else if (v !== false && v != null) n.setAttribute(k, v);
  }
  n.append(...kids.filter((k) => k != null && k !== false));
  return n;
}

let toastTimer;
function toast(text) {
  $('#toast').textContent = text;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => ($('#toast').textContent = ''), 2500);
}

async function copy(text, done = T.copied) {
  try {
    await navigator.clipboard.writeText(text);
  } catch {
    const t = el('textarea', { class: 'away' });
    t.value = text;
    document.body.append(t);
    t.select();
    document.execCommand('copy');
    t.remove();
  }
  toast(done);
}

const debounce = (fn, ms) => {
  let t;
  return () => {
    clearTimeout(t);
    t = setTimeout(fn, ms);
  };
};

// ---- Motor ----------------------------------------------------------------

let worker;
let seq = 0;
const waiting = new Map();

function call(pack, req) {
  if (!worker) {
    worker = new Worker(page.worker);
    worker.onmessage = ({ data }) => {
      const w = waiting.get(data.id);
      if (!w) return;
      waiting.delete(data.id);
      clearTimeout(w.timer);
      if (data.fail) w.no(new Error(T[data.fail]));
      else if ('error' in data) w.no(new Error(data.error));
      else w.yes(data.ok);
    };
  }
  return new Promise((yes, no) => {
    const id = ++seq;
    const timer = setTimeout(() => {
      worker.terminate();
      worker = null;
      for (const w of waiting.values()) {
        clearTimeout(w.timer);
        w.no(new Error(T.timeout));
      }
      waiting.clear();
    }, 15000);
    waiting.set(id, { yes, no, timer });
    worker.postMessage({ id, url: page.packs[pack], req });
  });
}

const run = (tool, input, params) =>
  call(tool.pack, {
    op: 'run',
    tool: tool.id,
    input,
    params,
    lang: page.lang,
    now_ms: Date.now(),
    entropy: [...crypto.getRandomValues(new Uint8Array(32))],
  });
const detect = (input) => call('detect', { op: 'detect', input, lang: page.lang });

let catalog;
const tools = () => (catalog ??= fetch(page.catalog).then((r) => r.json()).catch((e) => ((catalog = null), Promise.reject(e))));

// ---- Zincir yazımı: `araç ad=değer | araç` ---------------------------------

const quote = (v) =>
  /^[\w.+:#/-]+$/.test(v) ? v : `"${v.replace(/[\\"]/g, '\\$&').replace(/\n/g, '\\n').replace(/\t/g, '\\t')}"`;
const expression = (steps) =>
  steps.map((s) => [s.tool, ...Object.entries(s.params).map(([k, v]) => `${k}=${quote(v)}`)].join(' ')).join(' | ');

// ---- Formlar ---------------------------------------------------------------

function read(form) {
  const p = {};
  for (const i of form.elements) {
    if (!i.name || i.name === 'input') continue;
    if (i.type === 'checkbox') p[i.name] = String(i.checked);
    else if (i.type !== 'radio' || i.checked) p[i.name] = i.value;
  }
  return p;
}

function initial(i) {
  if (i.type === 'checkbox') return String(i.defaultChecked);
  if (i.tagName === 'SELECT') return [...i.options].find((o) => o.defaultSelected)?.value;
  return i.defaultValue;
}

/** Yalnızca varsayılandan farklı ayarlar: bağlantılar kısa kalsın. */
function changed(form) {
  const p = read(form);
  for (const i of form.elements) {
    if (!(i.name in p)) continue;
    if (i.type === 'radio' ? i.defaultChecked && i.checked : initial(i) === p[i.name]) delete p[i.name];
  }
  return p;
}

function fill(form, params) {
  for (const [k, v] of Object.entries(params)) {
    for (const i of form.elements) {
      if (i.name !== k) continue;
      if (i.type === 'radio') i.checked = i.value === v;
      else if (i.type === 'checkbox') i.checked = v === 'true';
      else i.value = v;
    }
  }
}

// ---- Bloklar ---------------------------------------------------------------

const copyButton = (text) => el('button', { type: 'button', class: 'mini', onclick: () => copy(text) }, T.copy);
const title = (t) => t && el('h3', {}, t);

const draw = {
  pairs: (b) =>
    el(
      'section',
      {},
      title(b.title),
      el(
        'dl',
        { class: 'pairs' },
        ...b.rows.flatMap(([k, v]) => [
          el('dt', {}, k),
          el('dd', {}, el('button', { type: 'button', title: T.copy, onclick: () => copy(v) }, v)),
        ]),
      ),
    ),

  table: (b) =>
    el(
      'section',
      {},
      title(b.title),
      el(
        'div',
        { class: 'scroll', tabindex: 0 },
        el(
          'table',
          {},
          el('thead', {}, el('tr', {}, ...b.head.map((h) => el('th', { scope: 'col' }, h)))),
          el('tbody', {}, ...b.rows.slice(0, 200).map((r) => el('tr', {}, ...r.map((c) => el('td', {}, c))))),
        ),
      ),
    ),

  marks: (b) =>
    el('section', {}, title(b.title), el('pre', { class: 'text' }, ...b.parts.map(([s, k]) => (k ? el('mark', { class: k }, s) : s)))),

  diff: (b) =>
    el(
      'div',
      { class: 'diff', tabindex: 0 },
      ...b.lines.map((l) =>
        el(
          'div',
          { class: { '+': 'add', '-': 'del', '…': 'gap' }[l.op] },
          el('i', {}, String(l.old ?? '')),
          el('i', {}, String(l.new ?? '')),
          el('b', {}, l.op),
          el('span', {}, ...l.parts.map(([s, hl]) => (hl ? el('mark', {}, s) : s))),
        ),
      ),
    ),

  notes: (b) =>
    el(
      'section',
      {},
      title(b.title),
      el(
        'ul',
        { class: 'notes' },
        ...b.items.map((n) => el('li', { class: n.level }, n.line && el('b', {}, `${T.line} ${n.line}`), n.text)),
      ),
    ),

  swatches: (b) =>
    el(
      'section',
      {},
      title(b.title),
      el(
        'div',
        { class: 'swatches' },
        ...b.colors.map(([c, name]) => {
          const chip = el('span');
          chip.style.background = c;
          return el('button', { type: 'button', title: `${T.copy}: ${c}`, onclick: () => copy(c) }, chip, name);
        }),
      ),
    ),

  bits: (b, set) => {
    const value = BigInt(b.value);
    const byte = [];
    for (let hi = b.width - 1; hi > 0; hi -= 8) {
      const cells = [];
      for (let i = hi; i > hi - 8; i--) {
        const f = b.fields.findIndex((f) => i <= f.hi && i >= f.lo);
        const on = (value >> BigInt(i)) & 1n;
        cells.push(
          el(
            'button',
            {
              type: 'button',
              disabled: !set,
              class: f < 0 ? (b.fields.length ? 'free' : null) : `f${f % 5}`,
              'aria-pressed': on ? 'true' : 'false',
              'aria-label': `bit ${i}${f < 0 ? '' : ` ${b.fields[f].name}`}`,
              'data-bit': i,
              onclick: () => set(b.bind, `0x${(value ^ (1n << BigInt(i))).toString(16).toUpperCase().padStart(b.width / 4, '0')}`),
            },
            el('small', {}, String(i)),
            on ? '1' : '0',
          ),
        );
      }
      byte.push(el('div', {}, ...cells));
    }
    return el(
      'section',
      {},
      set && title(T.bits),
      el('div', { class: 'bits' }, ...byte),
      b.fields.length > 0 && el('p', { class: 'legend' }, ...[...b.fields].reverse().map((f) => el('span', { class: `f${b.fields.indexOf(f) % 5}` }, f.name))),
    );
  },
};

/** Sonucu `box` içine çizer. `set(ayar, değer)`: tıklanabilir bitler için. */
function show(box, out, set) {
  const focus = document.activeElement?.dataset?.bit;
  const inside = box.contains(document.activeElement);
  const blocks = (out.blocks ?? []).map((b) => draw[b.type]?.(b, set)).filter(Boolean);
  const text =
    !out.text_hidden &&
    el('pre', { class: 'text', tabindex: 0 }, out.text || T.nothing);
  const bar =
    out.text !== '' &&
    el(
      'div',
      { class: 'bar' },
      el('button', { type: 'button', class: 'main', onclick: () => copy(out.text) }, T.copy),
      out.ext && el('button', { type: 'button', onclick: () => save(out.text, out.ext) }, T.save),
    );
  // Görsel anlatım yalnızca boyama ise (bitler, renk) metinden önce gelir.
  const first = blocks.filter((_, i) => ['bits', 'swatches'].includes(out.blocks[i].type) && i === 0);
  box.replaceChildren(...[...first, bar, text, ...blocks.filter((b) => !first.includes(b))].filter(Boolean));
  if (inside && focus != null) $(`[data-bit="${focus}"]`, box)?.focus();
}

function fail(box, e) {
  box.replaceChildren(el('pre', { class: 'error', role: 'alert' }, e.message));
}

function save(text, ext) {
  const a = el('a', { download: `romlab.${ext}`, href: URL.createObjectURL(new Blob([text])) });
  a.click();
  setTimeout(() => URL.revokeObjectURL(a.href), 1000);
}

// ---- Dosya ------------------------------------------------------------------

async function openFile(file, target) {
  if (!file) return;
  if (file.size > MAX) return toast(T.drop);
  target.value = await file.text();
  target.dispatchEvent(new Event('input', { bubbles: true }));
}

function acceptFiles(area) {
  area.addEventListener('dragover', (e) => {
    if (e.dataTransfer.types.includes('Files')) {
      e.preventDefault();
      area.classList.add('over');
    }
  });
  area.addEventListener('dragleave', () => area.classList.remove('over'));
  area.addEventListener('drop', (e) => {
    area.classList.remove('over');
    if (!e.dataTransfer.files.length) return;
    e.preventDefault();
    openFile(e.dataTransfer.files[0], area);
  });
}

const link = (tool, input, params) => {
  const h = new URLSearchParams(params);
  if (input != null) h.set('input', input);
  return `${page.base}/t/${tool}${h.size ? `#${h}` : ''}`;
};

// ---- Ana sayfa: akıllı kutu -------------------------------------------------

function home() {
  const box = $('#box');
  const found = $('#found');
  let turn = 0;

  const slip = (id, name, input, params) => el('a', { class: 'slip', href: link(id, input, params) }, name);

  async function look() {
    const mine = ++turn;
    const text = box.value;
    if (!text.trim()) return found.replaceChildren();
    try {
      const [all, guesses] = await Promise.all([tools(), detect(text)]);
      if (mine !== turn) return;
      const by = (id) => all.find((t) => t.id === id);
      const words = text.toLowerCase().trim().split(/\s+/);
      const weak = guesses.every((g) => ['case', 'hash', 'codec', 'diff'].includes(g.tool) && !['decode'].includes(new Map(g.params).get('mode')));
      const hits = weak && text.length < 60 && !text.includes('\n') ? all.filter((t) => words.every((w) => t.words.includes(w))) : [];
      // Aranan kelime ne kadar baştaysa (ad, sonra anahtar kelimeler) o kadar önce.
      hits.sort((a, b) => a.words.indexOf(words[0]) - b.words.indexOf(words[0]));
      if (hits.length) {
        return found.replaceChildren(el('p', { class: 'what' }, T.found), el('p', { class: 'slips' }, ...hits.map((t) => slip(t.id, t.name))));
      }
      const [top, ...rest] = guesses;
      const tool = by(top.tool);
      const params = Object.fromEntries(top.params);
      const out = el('div', { class: 'peek' });
      found.replaceChildren(
        el('p', { class: 'what' }, T.looks, ' ', el('b', { class: 'tag' }, top.what), slip(tool.id, `${tool.name} →`, text, params)),
        out,
        ...(rest.length ? [el('p', { class: 'slips' }, el('span', {}, T.also), ...rest.map((g) => slip(g.tool, by(g.tool).name, text, Object.fromEntries(g.params))))] : []),
      );
      try {
        const r = await run(tool, text, params);
        if (mine === turn) show(out, r);
      } catch (e) {
        if (mine === turn) fail(out, e);
      }
    } catch (e) {
      if (mine === turn) fail(found, e);
    }
  }

  box.addEventListener('input', debounce(look, 120));
  box.addEventListener('focus', () => (call('detect').catch(() => {}), tools().catch(() => {})), { once: true });
  acceptFiles(box);
  for (const b of document.querySelectorAll('[data-try]')) {
    b.addEventListener('click', () => {
      box.value = b.dataset.try;
      look();
    });
  }
  // "/" her yerden kutuya götürür.
  addEventListener('keydown', (e) => {
    if (e.key === '/' && !/^(INPUT|TEXTAREA|SELECT)$/.test(document.activeElement.tagName)) {
      e.preventDefault();
      box.focus();
    }
  });
  if (box.value) look();
}

// ---- Araç sayfası -----------------------------------------------------------

function toolPage() {
  const form = $('#form');
  const input = $('#input');
  const out = $('#out');
  const next = $('#next');
  const tool = { id: page.tool, pack: page.pack };
  let turn = 0;
  let result = '';

  function load() {
    const h = new URLSearchParams(location.hash.slice(1));
    if (![...h.keys()].length) return;
    if (input && h.has('input')) input.value = h.get('input');
    h.delete('input');
    fill(form, Object.fromEntries(h));
  }

  const set = (name, value) => {
    if (name === 'input') input.value = value;
    else fill(form, { [name]: value });
    go();
  };

  async function go() {
    const mine = ++turn;
    const slow = setTimeout(() => mine === turn && out.replaceChildren(el('p', { class: 'hint' }, T.working)), 400);
    try {
      const r = await run(tool, input?.value ?? '', read(form));
      if (mine !== turn) return;
      result = r.text;
      show(out, r, set);
      next.hidden = !result;
    } catch (e) {
      if (mine !== turn) return;
      // Boş girdide kırmızı hata yerine sakin bir ipucu.
      if (input && !input.value.trim()) out.replaceChildren(el('p', { class: 'hint' }, T.empty));
      else fail(out, e);
      next.hidden = true;
    } finally {
      clearTimeout(slow);
    }
  }

  const later = debounce(go, 150);
  form.addEventListener('input', (e) => {
    if (e.target.type !== 'file') later();
  });
  form.addEventListener('submit', (e) => (e.preventDefault(), go()));
  addEventListener('hashchange', () => (load(), go()));
  form.querySelectorAll('textarea').forEach(acceptFiles);
  $('#clear')?.addEventListener('click', () => {
    form.querySelectorAll('textarea').forEach((t) => (t.value = ''));
    input.focus();
    go();
  });
  $('#pick')?.addEventListener('click', () => $('#file').click());
  $('#file')?.addEventListener('change', (e) => (openFile(e.target.files[0], input), (e.target.value = '')));
  $('#again')?.addEventListener('click', () => {
    if (input) input.value = '';
    go();
  });
  $('#share').addEventListener('click', () => copy(new URL(link(tool.id, input?.value, changed(form)), location).href, T.linked));

  // "Sonucu şuna aktar": liste ancak dokununca iner.
  const pick = el('select', { id: 'send' }, el('option', { value: '' }, T.pick));
  next.append(el('label', { for: 'send' }, T.then), pick);
  const loadTools = async () => {
    if (pick.options.length > 1) return;
    try {
      for (const t of await tools()) if (t.input && pick.options.length) pick.append(el('option', { value: t.id }, t.name));
    } catch {
      toast(T.offline);
    }
  };
  pick.addEventListener('pointerenter', loadTools);
  pick.addEventListener('focus', loadTools);
  pick.addEventListener('change', () => {
    if (!pick.value) return;
    const c = expression([{ tool: tool.id, params: changed(form) }, { tool: pick.value, params: {} }]);
    location.href = `${page.base}/zincir#${new URLSearchParams({ c, input: input?.value ?? '' })}`;
  });

  load();
  go();
}

// ---- Zincir -----------------------------------------------------------------

async function chainPage() {
  const list = $('#steps');
  const input = $('#input');
  const add = $('#add');
  let turn = 0;
  let uid = 0;
  let all;
  try {
    all = await tools();
  } catch {
    return fail(list, new Error(T.offline));
  }

  add.append(el('option', { value: '' }, T.pick), ...groups(all));
  const steps = () => [...list.children].map((li) => ({ li, tool: li.tool, form: $('form', li), out: $('.out', li) }));
  const expr = () => expression(steps().map((s) => ({ tool: s.tool.id, params: changed(s.form) })));

  function append(id, params = {}) {
    const tool = all.find((t) => t.id === id);
    if (!tool) return;
    const form = el('form', { class: 'settings' });
    // Güvenli: kendi sunucumuzun ürettiği, kullanıcı verisi içermeyen form.
    form.innerHTML = tool.form;
    const n = ++uid;
    form.querySelectorAll('[id]').forEach((i) => (i.id += `-${n}`));
    form.querySelectorAll('label[for]').forEach((l) => (l.htmlFor += `-${n}`));
    fill(form, params);
    form.addEventListener('input', later);
    form.addEventListener('submit', (e) => e.preventDefault());
    const move = (li, by) => {
      const other = by < 0 ? li.previousElementSibling : li.nextElementSibling;
      if (!other) return;
      by < 0 ? other.before(li) : other.after(li);
      go();
    };
    const li = el(
      'li',
      { class: 'sheet' },
      el(
        'header',
        {},
        el('h2', {}, tool.name),
        el('button', { type: 'button', class: 'mini', onclick: () => move(li, -1) }, T.up),
        el('button', { type: 'button', class: 'mini', onclick: () => move(li, 1) }, T.down),
        el('button', { type: 'button', class: 'mini', onclick: () => (li.remove(), go()) }, T.remove),
      ),
      form,
      el('div', { class: 'out' }),
    );
    li.tool = tool;
    list.append(li);
  }

  async function go() {
    const mine = ++turn;
    const e = expr();
    $('#expr').textContent = e ? `romlab chain '${e.replaceAll("'", "'\\''")}'` : '';
    $('.expr').hidden = !e;
    let text = input.value;
    let stopped = false;
    for (const s of steps()) {
      if (stopped) {
        s.out.replaceChildren();
        continue;
      }
      try {
        const r = await run(s.tool, text, read(s.form));
        if (mine !== turn) return;
        show(s.out, r);
        text = r.text;
      } catch (err) {
        if (mine !== turn) return;
        fail(s.out, err);
        stopped = true;
      }
    }
  }
  const later = debounce(go, 150);

  async function load() {
    const h = new URLSearchParams(location.hash.slice(1));
    list.replaceChildren();
    input.value = h.get('input') ?? 'eyJhZCI6IkFkYSIsImRpbGxlciI6WyJydXN0IiwiYyJdfQ==';
    const c = h.get('c') ?? 'codec mode=decode | convert to=yaml';
    try {
      for (const s of c ? await call('detect', { op: 'parse_chain', expr: c, lang: page.lang }) : []) append(s.tool, s.params);
    } catch (e) {
      toast(e.message);
    }
    go();
  }

  input.addEventListener('input', later);
  acceptFiles(input);
  add.addEventListener('change', () => {
    append(add.value);
    add.value = '';
    go();
    list.lastElementChild?.scrollIntoView({ block: 'nearest' });
  });
  $('#share').addEventListener('click', () =>
    copy(new URL(`${page.base}/zincir#${new URLSearchParams({ c: expr(), input: input.value })}`, location).href, T.linked),
  );
  addEventListener('hashchange', load);
  load();
}

function groups(all) {
  const by = new Map();
  for (const t of all) if (t.input) by.set(t.category, [...(by.get(t.category) ?? []), t]);
  return [...by].map(([label, ts]) => el('optgroup', { label }, ...ts.map((t) => el('option', { value: t.id }, t.name))));
}

// ---- Her sayfa --------------------------------------------------------------

function theme(v) {
  if (v) document.documentElement.dataset.mat = v;
}
try {
  theme(localStorage.mat);
} catch {}
$('#flip').addEventListener('click', () => {
  const dark = matchMedia('(prefers-color-scheme: dark)').matches;
  const now = document.documentElement.dataset.mat ?? (dark ? 'dark' : 'light');
  const to = now === 'dark' ? 'light' : 'dark';
  theme(to);
  try {
    localStorage.mat = to;
  } catch {}
});

for (const pre of document.querySelectorAll('.elsewhere pre, .doc pre, .expr pre')) {
  pre.after(el('button', { type: 'button', class: 'mini', onclick: () => copy(pre.textContent) }, T.copy));
}

if ('serviceWorker' in navigator) {
  addEventListener('load', () => navigator.serviceWorker.register('/sw.js').catch(() => {}));
  $('#offline').addEventListener('click', async (e) => {
    const b = e.currentTarget;
    b.disabled = true;
    toast(T.saving);
    const { active } = await navigator.serviceWorker.ready;
    const ch = new MessageChannel();
    ch.port1.onmessage = ({ data }) => {
      b.disabled = false;
      toast(data ? T.saved : T.save_failed);
    };
    active.postMessage('save', [ch.port2]);
  });
} else {
  $('#offline').remove();
}

({ home, tool: toolPage, chain: chainPage })[page.page]?.();
