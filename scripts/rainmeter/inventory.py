"""Inventory of third-party Rainmeter skins, read as data, to plan their adaptation.

Usage: python -I scripts/rainmeter/inventory.py <repo-folder>... > inventory.json
       python -I scripts/rainmeter/inventory.py --md <repo-folder>...  (Markdown summary)

It never runs anything from the skins: it only reads their .ini and .inc files.
"""

import json
import re
import sys
from collections import Counter
from pathlib import Path

# What the engine can already show, per Rainmeter measure or plugin (docs/adaptar-skins.md).
SUPPORTED_MEASURES = {
    "cpu", "memory", "physicalmemory", "swapmemory", "netin", "netout", "nettotal",
    "freediskspace", "time", "calc", "uptime", "string",
}
SUPPORTED_PLUGINS = {
    "nowplaying", "webnowplaying", "audiolevel", "usagemonitor", "powerplugin",
    "sysinfo", "mediakey", "actiontimer",
}
# Plugins and measures that need a new data source in the engine.
NEEDS_SOURCE = {
    "win7audioplugin", "ping", "wifistatus", "recyclemanager", "folderinfo", "registry",
    "process", "quoteplugin", "fileview", "hwinfo", "coretemp", "speedfanplugin",
}
SKIP_FILES = {"rmskin.ini", "settings.ini"}
METER_TYPES = ("string", "image", "bar", "roundline", "line", "histogram", "rotator",
               "shape", "button", "bitmap")


def read_text(path: Path) -> str:
    raw = path.read_bytes()
    if raw.startswith(b"\xff\xfe") or raw.startswith(b"\xfe\xff"):
        return raw.decode("utf-16")
    if raw.startswith(b"\xef\xbb\xbf"):
        return raw[3:].decode("utf-8", "replace")
    try:
        return raw.decode("utf-8")
    except UnicodeDecodeError:
        return raw.decode("cp1252", "replace")


def parse_ini(text: str) -> dict[str, dict[str, str]]:
    sections: dict[str, dict[str, str]] = {}
    current = sections.setdefault("", {})
    for line in text.splitlines():
        line = line.strip()
        if not line or line.startswith(";"):
            continue
        if line.startswith("[") and line.endswith("]"):
            current = sections.setdefault(line[1:-1].strip(), {})
        elif "=" in line:
            key, value = line.split("=", 1)
            current[key.strip().lower()] = value.strip()
    return sections


def classify(sections: dict[str, dict[str, str]]) -> dict:
    meters, measures, plugins, scripts, bangs = Counter(), Counter(), Counter(), [], Counter()
    images, fonts, flags = set(), set(), set()
    for name, keys in sections.items():
        if "meter" in keys:
            meters[keys["meter"].lower()] += 1
        if "measure" in keys:
            kind = keys["measure"].lower()
            measures[kind] += 1
            if kind == "plugin":
                plugin = keys.get("plugin", "").lower().split("\\")[-1].removesuffix(".dll")
                plugins[plugin] += 1
            if kind == "script":
                scripts.append(keys.get("scriptfile", "?"))
            if kind == "webparser":
                flags.add("webparser:" + re.sub(r"https?://([^/]+).*", r"\1", keys.get("url", "?")))
        for key, value in keys.items():
            if key in ("imagename", "image", "imagepath", "buttonimage") and value:
                images.add(value)
            if key == "fontface" and value and not value.startswith("#"):
                fonts.add(value)
            if key == "dynamicvariables" and value == "1":
                flags.add("dynamic")
            if key.startswith(("mouseover", "mouseleave")):
                flags.add("hover")
            if key.endswith("action") or key.startswith("ifcondition") or key.endswith("bang"):
                for bang in re.findall(r"!\s*([A-Za-z]+)", value):
                    bangs[bang.lower()] += 1
            if key.startswith("@include"):
                flags.add("include")
    return {
        "meters": dict(meters), "measures": dict(measures), "plugins": dict(plugins),
        "scripts": scripts, "bangs": dict(bangs), "images": len(images),
        "fonts": sorted(fonts), "flags": sorted(flags),
    }


def tier(info: dict) -> str:
    """A: maps straight. B: needs simplifying. C: needs a new data source. D: no."""
    unknown_plugins = {p for p in info["plugins"] if p not in SUPPORTED_PLUGINS}
    if unknown_plugins & NEEDS_SOURCE:
        return "C"
    if any(f.startswith("webparser:") and "open-meteo" not in f for f in info["flags"]):
        return "C"
    if info["scripts"] or unknown_plugins or "hover" in info["flags"]:
        return "B"
    if set(info["measures"]) - SUPPORTED_MEASURES - {"plugin", "script", "webparser"}:
        return "B"
    if not info["meters"]:
        return "D"
    return "A"


def resources(ini: Path, repo: Path) -> Path:
    for folder in ini.parents:
        if (folder / "@Resources").is_dir():
            return folder / "@Resources"
        if folder == repo:
            break
    return repo / "@Resources"


def with_includes(ini: Path, repo: Path, depth: int = 0) -> dict[str, dict[str, str]]:
    """Sections of a skin plus those of its @Include files (#@# and #CURRENTPATH# only)."""
    sections = parse_ini(read_text(ini))
    if depth > 4:
        return sections
    for keys in list(sections.values()):
        for key, value in list(keys.items()):
            if not key.startswith("@include"):
                continue
            path = value.replace("#@#", str(resources(ini, repo)) + "/")
            path = path.replace("#CURRENTPATH#", str(ini.parent) + "/").replace("\\", "/")
            target = Path(path)
            if "#" in path or not target.is_file():
                continue
            for name, extra in with_includes(target, repo, depth + 1).items():
                sections.setdefault(name, {}).update(
                    {k: v for k, v in extra.items() if k not in sections.get(name, {})})
    return sections


def skins(repo: Path):
    for ini in sorted(repo.rglob("*.ini")):
        rel = ini.relative_to(repo)
        if ".git" in rel.parts or "@Resources" in rel.parts or ini.name.lower() in SKIP_FILES:
            continue
        sections = with_includes(ini, repo)
        info = classify(sections)
        if not info["meters"] and not info["measures"]:
            continue
        info["path"] = rel.as_posix()
        info["tier"] = tier(info)
        info["light_variant"] = bool(re.search(r"-light\.ini$", ini.name, re.I))
        info["helper"] = bool(re.search(r"driver|replica|bridge|controller", rel.as_posix(), re.I))
        yield info


def main(argv: list[str]) -> None:
    markdown = "--md" in argv
    repos = [Path(a) for a in argv if a != "--md"]
    result = {repo.name: list(skins(repo)) for repo in repos}
    if not markdown:
        json.dump(result, sys.stdout, ensure_ascii=False, indent=1)
        return
    for repo, items in result.items():
        main_items = [i for i in items if not i["light_variant"] and not i["helper"]]
        tiers = Counter(i["tier"] for i in main_items)
        print(f"## {repo}: {len(main_items)} skins ({len(items)} .ini)  "
              + "  ".join(f"{t}={tiers[t]}" for t in "ABCD"))
        print()
        print("| Skin | Nivel | Elementos | Medidas y plugins | Lua | Marcas |")
        print("|---|---|---|---|---|---|")
        for i in main_items:
            meters = " ".join(f"{k}{v}" for k, v in sorted(i["meters"].items()))
            meas = " ".join(f"{k}{v}" for k, v in sorted(i["measures"].items()) if k != "plugin")
            plug = " ".join(sorted(i["plugins"]))
            print(f"| {i['path']} | {i['tier']} | {meters} | {meas} {plug} | "
                  f"{len(i['scripts'])} | {' '.join(i['flags'])} |")
        print()


if __name__ == "__main__":
    main(sys.argv[1:])
