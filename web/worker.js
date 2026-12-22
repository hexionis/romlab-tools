// WASM paketlerini ana sayfadan ayrı çalıştırır: ağır bir girdi sayfayı
// dondurmaz, gerekirse bu işçi durdurulup yenisi açılır.
const packs = new Map();
const enc = new TextEncoder();
const dec = new TextDecoder();

function load(url) {
  if (!packs.has(url)) {
    const p = WebAssembly.instantiateStreaming(fetch(url), {}).then((r) => r.instance.exports);
    p.catch(() => packs.delete(url));
    packs.set(url, p);
  }
  return packs.get(url);
}

onmessage = async ({ data: { id, url, req } }) => {
  let x;
  try {
    x = await load(url);
  } catch {
    return postMessage({ id, fail: 'offline' });
  }
  if (!req) return postMessage({ id, ok: true });
  try {
    const bytes = enc.encode(JSON.stringify(req));
    const ptr = x.alloc(bytes.length);
    new Uint8Array(x.memory.buffer).set(bytes, ptr);
    const out = x.call(ptr, bytes.length);
    const len = new DataView(x.memory.buffer).getUint32(out, true);
    const reply = JSON.parse(dec.decode(new Uint8Array(x.memory.buffer, out + 4, len)));
    x.release(out, len);
    postMessage({ id, ...reply });
  } catch {
    packs.delete(url); // Çöken bir örnek yeniden kullanılmaz.
    postMessage({ id, fail: 'crash' });
  }
};
