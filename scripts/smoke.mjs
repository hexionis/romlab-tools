// Çalışan siteyi baştan sona yoklar: sayfalar, dosyalar ve her araç.
// Tarayıcıdaki WASM ile API'nin aynı sonucu verdiğini de denetler.
//   node scripts/smoke.mjs [adres]
const site = process.argv[2] ?? 'http://localhost:8080';
const get = async (path) => {
  const r = await fetch(site + path);
  if (!r.ok) throw new Error(`${path}: ${r.status}`);
  return r;
};
const problems = [];
const check = (ok, what) => ok || problems.push(what);

const home = await (await get('/')).text();
const { packs } = JSON.parse(home.match(/id="page">(.*?)<\/script>/s)[1]);
const sitemap = await (await get('/sitemap.xml')).text();
const paths = [...sitemap.matchAll(/<loc>https?:\/\/[^/]+(\/[^<]*)<\/loc>/g)].map((m) => m[1]);
const extra = ['/llms.txt', '/openapi.json', '/sw.js', '/manifest.webmanifest', '/favicon.svg', '/healthz'];
const assets = [...home.matchAll(/(?:src|href)="(\/a\/[^"]+)"/g)].map((m) => m[1]);
await Promise.all([...paths, ...extra, ...assets].map((p) => get(p).catch((e) => problems.push(e.message))));

const wasm = {};
for (const [name, url] of Object.entries(packs)) {
  wasm[name] = (await WebAssembly.instantiate(await (await get(url)).arrayBuffer(), {})).instance.exports;
}
function call(pack, req) {
  const x = wasm[pack];
  const bytes = new TextEncoder().encode(JSON.stringify(req));
  const ptr = x.alloc(bytes.length);
  new Uint8Array(x.memory.buffer).set(bytes, ptr);
  const out = x.call(ptr, bytes.length);
  const len = new DataView(x.memory.buffer).getUint32(out, true);
  const text = new TextDecoder().decode(new Uint8Array(x.memory.buffer, out + 4, len));
  x.release(out, len);
  return JSON.parse(text);
}

const tools = await (await get('/api/v1/tools?lang=tr')).json();
// Saate ya da rastgeleliğe bağlı olanlar birebir karşılaştırılmaz.
const moving = new Set(['uuid', 'password', 'timestamp', 'jwt', 'cron']);
for (const t of tools) {
  const input = t.schema.properties.input?.examples[0] ?? '';
  const run = { op: 'run', tool: t.id, input, params: {}, lang: 'tr', now_ms: Date.now(), entropy: Array(32).fill(7) };
  const local = call(t.pack, run);
  check(local.ok?.text, `${t.id}: WASM ${JSON.stringify(local).slice(0, 200)}`);
  const r = await fetch(`${site}/api/v1/tools/${t.id}`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ input, lang: 'tr' }),
  });
  const remote = await r.json();
  check(r.ok, `${t.id}: API ${r.status} ${remote.error}`);
  if (!moving.has(t.id)) check(JSON.stringify(local.ok) === JSON.stringify(remote), `${t.id}: WASM ve API farklı`);
}

console.log(`${paths.length} sayfa, ${tools.length} araç, ${Object.keys(wasm).length} paket denetlendi.`);
if (problems.length) {
  console.error(problems.join('\n'));
  process.exit(1);
}
