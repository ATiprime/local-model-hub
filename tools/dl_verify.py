"""单线程下载 + sha256 校验。用法：
python dl_verify.py <repo_id> <out_dir> <file>
先用 HEAD 取 ETag(=sha256)，再整段下载到 .part，校验通过后改名。
"""
import hashlib
import os
import sys
import time
import urllib.request

UA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) hf-downloader"


def main(repo, outdir, fname):
    url = "https://hf-mirror.com/%s/resolve/main/%s" % (repo, fname)
    req = urllib.request.Request(url, method="HEAD", headers={"User-Agent": UA})
    with urllib.request.urlopen(req, timeout=60) as r:
        size = int(r.headers["Content-Length"])
        etag = (r.headers.get("ETag") or "").strip('"')
    dest = os.path.join(outdir, fname)
    part = dest + ".part"
    print("远端大小 %.2f GB  sha256=%s" % (size / 1e9, etag), flush=True)

    if os.path.exists(dest) and os.path.getsize(dest) == size:
        h = hashlib.sha256()
        with open(dest, "rb") as f:
            for b in iter(lambda: f.read(8 << 20), b""):
                h.update(b)
        if h.hexdigest() == etag:
            print("已存在且校验通过，跳过", flush=True)
            return
        print("已存在但校验失败，重新下载", flush=True)

    h = hashlib.sha256()
    got = 0
    t0 = time.time()
    req = urllib.request.Request(url, headers={"User-Agent": UA})
    with urllib.request.urlopen(req, timeout=120) as r, open(part, "wb") as f:
        while True:
            buf = r.read(4 << 20)
            if not buf:
                break
            f.write(buf)
            h.update(buf)
            got += len(buf)
            el = max(time.time() - t0, 0.001)
            print("\r%5.2f%%  %.2f/%.2f GB  %.1f MB/s"
                  % (100.0 * got / size, got / 1e9, size / 1e9, got / el / 1e6),
                  end="", flush=True)
    print("", flush=True)
    if got != size:
        print("大小不符: %d vs %d" % (got, size))
        sys.exit(2)
    if h.hexdigest() != etag:
        print("sha256 不符: %s vs %s" % (h.hexdigest(), etag))
        sys.exit(3)
    os.replace(part, dest)
    print("校验通过，已落盘 %s" % dest, flush=True)


if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2], sys.argv[3])
