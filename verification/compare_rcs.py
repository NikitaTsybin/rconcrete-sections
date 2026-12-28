"""Compare two geometry_snapshot JSONL files from the same platform and build mode."""
import argparse
import csv
import hashlib
import json
from pathlib import Path
from collections import Counter

FIELDS = ("A", "yc", "zc", "Sy", "Sz", "Iy", "Iz", "Iyz", "iy", "iz",
          "Wy_min", "Wy_max", "Wz_min", "Wz_max", "I1", "I2", "angle_deg",
          "y_min", "z_min", "y_max", "z_max", "regions")


def flatten(value):
    if isinstance(value, list):
        for item in value:
            yield from flatten(item)
    else:
        yield value


def compare(before, after, out):
    counts = Counter()
    changes = []
    maxima = dict.fromkeys(FIELDS, 0)
    hashes = [hashlib.sha256(), hashlib.sha256()]
    with before.open("rb") as a, after.open("rb") as b, out.open(
            "w", encoding="utf-8-sig", newline="") as file:
        writer = csv.writer(file, delimiter=";")
        writer.writerow(["Сортамент", "Профиль", "Форма", "Совпадение геометрии"] +
                        [f"{k} {label}" for k in FIELDS for label in ("до", "после", "Δ")])
        for x, y in zip(a, b, strict=True):
            for h, row in zip(hashes, (x, y)):
                h.update(row)
            old, new = json.loads(x), json.loads(y)
            old_p, new_p = old.pop("p"), new.pop("p")
            if old["id"] != new["id"]:
                raise ValueError(f"Different records: {old['id']} vs {new['id']}")
            catalog, name, form = old["id"]
            group = catalog if catalog in {"standard", "parametric"} else "rolled"
            counts[group, form] += 1
            if old != new or old_p != new_p:
                changes.append(old["id"])
            data = [catalog, name, form, "да" if old == new else "нет"]
            for key, v, w in zip(FIELDS, flatten(old_p), flatten(new_p), strict=True):
                if v == w:
                    delta = 0
                elif v is None or w is None:
                    delta = "изменена определённость"
                else:
                    delta = w - v
                    maxima[key] = max(maxima[key], abs(delta))
                data.extend([v, w, delta])
            writer.writerow(data)
    print("Profiles", dict(counts))
    print("Max |delta|", maxima)
    print("SHA256", *[h.hexdigest() for h in hashes])
    print("Total", sum(counts.values()), "changed", len(changes))
    if changes or not counts:
        raise SystemExit(f"Check snapshots: {changes[:12]}")


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("before", type=Path)
    cli.add_argument("after", type=Path)
    cli.add_argument("csv", type=Path)
    args = cli.parse_args()
    compare(args.before, args.after, args.csv)
