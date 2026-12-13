import sys
import cv2

if len(sys.argv) < 3:
    sys.exit("usage: canny.py <src> <dst> [low] [high]")

src, dst = sys.argv[1], sys.argv[2]
lo = int(sys.argv[3]) if len(sys.argv) > 3 else 100
hi = int(sys.argv[4]) if len(sys.argv) > 4 else 200

img = cv2.imread(src)
if img is None:
    sys.exit("cannot read " + src)

h, w = img.shape[:2]
gray = cv2.cvtColor(img, cv2.COLOR_BGR2GRAY)
gray = cv2.GaussianBlur(gray, (5, 5), 0)
edges = cv2.Canny(gray, lo, hi)
cv2.imwrite(dst, cv2.cvtColor(edges, cv2.COLOR_GRAY2BGR))
print("%dx%d" % (w, h))
