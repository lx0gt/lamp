# lamp's interface is stored in a few pieces under ui-parts/ (each small enough to upload). This joins them into ui/index.html.
import glob, os

root = os.path.join(os.path.dirname(__file__), "..")
parts = sorted(glob.glob(os.path.join(root, "ui-parts", "part*.txt")))
if not parts:
    raise SystemExit("no interface pieces found in ui-parts/")
os.makedirs(os.path.join(root, "ui"), exist_ok=True)
with open(os.path.join(root, "ui", "index.html"), "wb") as out:
    for p in parts:
        with open(p, "rb") as f:
            out.write(f.read())
print("joined", len(parts), "pieces into ui/index.html")
