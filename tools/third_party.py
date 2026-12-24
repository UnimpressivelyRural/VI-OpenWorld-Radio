"""Writes THIRD_PARTY_LICENSES.txt: the license of every Rust library in the Windows builds. Run after changing
dependencies: python tools/third_party.py"""
import glob, json, os, subprocess
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
packages = {}
for part in ("asi", "gui"):
    meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked",
                                               "--filter-platform", "x86_64-pc-windows-gnu"], cwd=os.path.join(root, part)))
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    todo, seen = [meta["resolve"]["root"]], set()
    while todo:
        i = todo.pop()
        if i in seen:
            continue
        seen.add(i)
        todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] != "dev" for k in d["dep_kinds"])]
    for p in meta["packages"]:
        if p["id"] in seen and p["source"]:
            packages[(p["name"], p["version"])] = p
texts, listing = {}, []
for (name, version), p in sorted(packages.items()):
    listing.append(f"{name} {version}: {p['license'] or 'see files'}")
    folder = os.path.dirname(p["manifest_path"])
    files = [f for pat in ("LICENSE*", "LICENCE*", "COPYING*", "NOTICE*", "fonts/*.txt") for f in glob.glob(os.path.join(folder, pat))]
    for f in sorted(files):
        if os.path.isfile(f):
            text = open(f, encoding="utf-8", errors="replace").read().replace("\r\n", "\n").strip()
            texts.setdefault(text, []).append(f"{name} {version} ({os.path.basename(f)})")
with open(os.path.join(root, "THIRD_PARTY_LICENSES.txt"), "w", encoding="utf-8", newline="\n") as out:
    out.write("Libraries built into VI OpenWorld Radio\n\n" + "\n".join(listing) + "\n")
    for text, users in texts.items():
        out.write("\n" + "=" * 78 + "\n" + "\n".join(users) + "\n" + "=" * 78 + "\n" + text + "\n")
print(len(packages), "libraries")
