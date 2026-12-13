"""断点续传下载（单流 + 自动重试），用于大文件。用法：
python dl_resume.py <repo_id> <文件名>
完成后把 .part 改名为正式文件。
"""
import os
import sys
import time
import urllib.request

UA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) hf-downloader"
OUT = r"D:\models\Qwen3-4B-abliterated"


def run(repo, fname):
    url = "https://hf-mirror.com/%s/resolve/main/%s" % (repo, fname)
    dest = os.path.join(OUT, fname)
    part = dest + ".part"
    req = urllib.request.Request(url, method="HEAD", headers={"User-Agent": UA})
    with urllib.request.urlopen(req, timeout=60) as r:
        size = int(r.headers["Content-Length"])
    print("目标 %.2f GB" % (size / 1e9), flush=True)
    for attempt in range(1, 60):
        have = os.path.getsize(part) if os.path.exists(part) else 0
        if have >= size:
            break
        try:
            hdr = {"User-Agent": UA}
            if have:
                hdr["Range"] = "bytes=%d-" % have
            print("第 %d 次续传，从 %.2f GB 开始" % (attempt, have / 1e9), flush=True)
            t0 = time.time()
            with urllib.request.urlopen(
                urllib.request.Request(url, headers=hdr), timeout=90
            ) as r, open(part, "ab" if have else "wb") as f:
                while True:
                    buf = r.read(8 << 20)
                    if not buf:
                        break
                    f.write(buf)
                    have += len(buf)
                    el = max(time.time() - t0, 0.001)
                    print(
                        "\r%5.2f%%  %.2f/%.2f GB  %.1f MB/s"
                        % (100.0 * have / size, have / 1e9, size / 1e9, have / el / 1e6),
                        end="",
                        flush=True,
                    )
            print("", flush=True)
        except Exception as e:  # noqa: BLE001
            print("中断: %s" % e, flush=True)
            time.sleep(3)
    if os.path.getsize(part) != size:
        print("未完成：%d / %d" % (os.path.getsize(part), size), flush=True)
        sys.exit(2)
    os.replace(part, dest)
    print("完成 %s（%.2f GB）" % (dest, size / 1e9), flush=True)


if __name__ == "__main__":
    run(sys.argv[1], sys.argv[2])
