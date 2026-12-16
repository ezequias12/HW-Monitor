"""Writes the licences of the Rust crates inside the app: licenses.py <output>."""
import json
import pathlib
import subprocess
import sys

TARGETS = ["x86_64-pc-windows-msvc", "aarch64-pc-windows-msvc"]
NAMES = ("license", "licence", "copying", "notice", "copyright")

packages = {}
for target in TARGETS:
    run = ["cargo", "metadata", "--locked", "--format-version", "1", "--filter-platform", target]
    data = json.loads(subprocess.run(run, check=True, capture_output=True).stdout)
    wanted = {node["id"] for node in data["resolve"]["nodes"]}
    packages.update({p["id"]: p for p in data["packages"] if p["id"] in wanted and p["source"]})

texts = {}
out = ["HW Monitor incluye estos componentes de terceros.\n"]
for package in sorted(packages.values(), key=lambda p: (p["name"], p["version"])):
    out.append(f"{package['name']} {package['version']}: {package['license'] or 'ver texto'} {package['repository'] or ''}")
    folder = pathlib.Path(package["manifest_path"]).parent
    for file in sorted(folder.iterdir()):
        if file.is_file() and file.name.lower().startswith(NAMES):
            text = file.read_text(encoding="utf-8", errors="replace").strip()
            texts.setdefault(text, []).append(f"{package['name']} {package['version']}")
for text, users in texts.items():
    out += ["", "=" * 78, ", ".join(users), "-" * 78, text]
pathlib.Path(sys.argv[1]).write_text("\n".join(out) + "\n", encoding="utf-8")
print(len(packages), "crates,", len(texts), "texts")
