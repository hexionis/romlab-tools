import json,re,sys,pathlib,urllib.request,urllib.error
from concurrent.futures import ThreadPoolExecutor
base,out=sys.argv[1].rstrip("/"),pathlib.Path(sys.argv[2])
def get(p,ok=(200,)):
    r=urllib.request.Request(base+p,headers={"User-Agent":"yayin-dokumu"})
    try: x=urllib.request.urlopen(r,timeout=20); return x.status,x.read()
    except urllib.error.HTTPError as e: return e.code,e.read()
sw=get("/sw.js")[1].decode()
al=json.loads(re.search(r"const ALL = (\[.*?\]);",sw,re.S)[1])
paths=al+["/favicon.svg","/robots.txt","/sitemap.xml","/llms.txt","/manifest.webmanifest","/sw.js"]
def save(p):
    s,b=get(p); assert s==200,(p,s)
    f="index.html" if p=="/" else p[1:]
    if "." not in f.rsplit("/",1)[-1]: f+=".html"
    q=out/f; q.parent.mkdir(parents=True,exist_ok=True); q.write_bytes(b); return len(b)
with ThreadPoolExecutor(8) as ex: n=list(ex.map(save,dict.fromkeys(paths)))
s,b=get("/bu-sayfa-yok-404"); assert s==404; (out/"404.html").write_bytes(b)
print(len(n)+1,"dosya",sum(n),"bayt")
