// Çevrimdışı mod. Özetli dosyalar (/a/...) hiç değişmez: önce önbellek.
// Sayfalar: önce ağ, olmazsa önbellek. API ve MCP'ye karışmaz.
const NAME = 'romlab-__VERSION__';
const CORE = __CORE__;
const ALL = __ALL__;

addEventListener('install', (e) => {
  e.waitUntil(caches.open(NAME).then((c) => c.addAll(CORE)).then(() => skipWaiting()));
});

addEventListener('activate', (e) => {
  e.waitUntil(
    (async () => {
      const now = await caches.open(NAME);
      const wanted = new Set(ALL);
      let full = false;
      for (const name of await caches.keys()) {
        if (name === NAME) continue;
        const old = await caches.open(name);
        // Değişmeyen dosyalar yeniden inmesin; kullanıcı tüm siteyi
        // kaydettiyse yeni sürüm de tam kaydedilsin.
        for (const req of await old.keys()) {
          const { pathname } = new URL(req.url);
          if (pathname === '/__full') full = true;
          else if (pathname.startsWith('/a/') && wanted.has(pathname)) await now.put(req, await old.match(req));
        }
        await caches.delete(name);
      }
      await clients.claim();
      if (full) await saveAll().catch(() => {});
    })(),
  );
});

async function saveAll() {
  const c = await caches.open(NAME);
  for (const url of ALL) {
    if (url.startsWith('/a/') && (await c.match(url))) continue;
    await c.add(url);
  }
  await c.put('/__full', new Response('1'));
}

addEventListener('message', (e) => {
  if (e.data !== 'save') return;
  e.waitUntil(saveAll().then(() => e.ports[0].postMessage(true), () => e.ports[0].postMessage(false)));
});

addEventListener('fetch', (e) => {
  const url = new URL(e.request.url);
  if (e.request.method !== 'GET' || url.origin !== location.origin) return;
  if (url.pathname.startsWith('/a/')) {
    e.respondWith(
      caches.match(e.request).then(
        (hit) =>
          hit ||
          fetch(e.request).then((res) => {
            if (res.ok) {
              const copy = res.clone();
              e.waitUntil(caches.open(NAME).then((c) => c.put(e.request, copy)));
            }
            return res;
          }),
      ),
    );
  } else if (e.request.mode === 'navigate' && ALL.includes(url.pathname)) {
    e.respondWith(
      fetch(e.request).then(
        (res) => {
          if (res.ok) {
            const copy = res.clone();
            e.waitUntil(caches.open(NAME).then((c) => c.put(url.pathname, copy)));
          }
          return res;
        },
        async () => (await caches.match(url.pathname)) || (await caches.match('/')) || Response.error(),
      ),
    );
  }
});
