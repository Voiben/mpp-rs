import sys
from pymppwriter.reader import _Reader
import pymppwriter.blocks as B

for path in sys.argv[1:]:
    print("==", path)
    r = _Reader(path)
    for k in sorted(r.props):
        raw = r.props[k]
        try:
            t = B.decode_unicode(raw)
        except Exception:
            t = ""
        if t and len(t) < 300 and all(32 <= ord(c) < 0x3000 for c in t):
            print(f"  {k}: {t!r}")
    print()
