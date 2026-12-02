import sys
from pymppwriter.cfb import load_cfb

def walk(node, path=""):
    for name, child in node.children.items():
        p = path + "/" + name
        if isinstance(child, (bytes, bytearray)):
            print(f"{len(child):8d}  {p}")
        else:
            walk(child, p)

for path in sys.argv[1:]:
    print("==", path)
    walk(load_cfb(path))
    print()
