"""Rebuild or check direct GitHub links to every registered RCS drawing."""
import argparse
import json
import os
from pathlib import Path

DATA = Path(__file__).resolve().parents[1] / "data"
BEGIN = "<!-- catalog_index.py -->"
END = "<!-- /catalog_index.py -->"


def load(file):
    return json.loads(file.read_text(encoding="utf-8"))


def link(base, file, label):
    assert file.exists(), file
    return f"[{label}]({Path(os.path.relpath(file, base)).as_posix()})"


def table(base, rows):
    lines = ["| Сечение | Документ или пример | Построение | Параметры | Размеры |",
             "|---|---|---|---|---|"]
    for folder, name, form, rcs, sizes, source in rows:
        meta = rcs.with_name("form.json")
        assert load(meta)["id"] == form, folder
        doc = link(base, folder / "catalog.json", source) if source else "Пример"
        cells = [link(base, folder / "README.md", name) if base != folder else name,
                 doc, link(base, rcs, f"geometry.rcs · {form}"),
                 link(base, meta, "form.json"), link(base, sizes, sizes.name)]
        lines.append("| " + " | ".join(cells) + " |")
    return "\n".join(lines)


def entries(kind):
    if kind == "rolled":
        for info in sorted((DATA / kind).glob("*/family.json"), key=lambda f: load(f)["order"]):
            family = load(info)
            for path in sorted(info.parent.glob("*/catalog.json")):
                c = load(path)
                d = path.parent
                yield (d, family["label"], c["form"], (d / c["template"]).resolve(),
                       d / "geometry.tsv", c["standard"])
    else:
        for sizes in sorted((DATA / kind).glob("*/geometry.json")):
            d = sizes.parent
            ref = d / "template.json"
            if ref.exists():
                c = load(ref)
                rcs = (d / c["template"]).resolve()
                assert load(rcs.with_name("form.json"))["id"] == c["form"]
            else:
                rcs = d / "geometry.rcs"
            form = load(rcs.with_name("form.json"))
            yield d, form["label"], form["id"], rcs, sizes, None


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    stale = []

    def update(folder, heading, content):
        page = folder / "README.md"
        old = page.read_text(encoding="utf-8") if page.exists() else ""
        block = f"{BEGIN}\n{content}\n{END}"
        if BEGIN in old:
            prefix, rest = old.split(BEGIN, 1)
            new = prefix + block + rest.split(END, 1)[1]
        else:
            new = f"# {heading}\n\n{block}\n" + ("\n" + old if old else "")
        if old != new:
            stale.append(str(page.relative_to(DATA)))
            if not args.check:
                page.write_bytes(new.encode())

    index = []
    for kind, title in [("rolled", "Прокат"), ("standard", "Простые сечения"),
                        ("parametric", "Параметрические сечения")]:
        rows = list(entries(kind))
        for row in rows:
            d, name, _, _, _, source = row
            update(d, name + (f" · {source}" if source else ""), table(d, [row]))
        if kind == "rolled":
            for folder in sorted({r[0].parent for r in rows}):
                items = [r for r in rows if r[0].parent == folder]
                update(folder, items[0][1], table(folder, items))
        update(DATA / kind, title, table(DATA / kind, rows))
        index.append(f"### {title}\n\n" + table(DATA, rows))
    update(DATA, "Каталог сечений", "\n\n".join(index))
    if args.check and stale:
        raise SystemExit("Run python verification/catalog_index.py for " + ", ".join(stale))


if __name__ == "__main__":
    main()
