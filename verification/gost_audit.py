"""Reproduce the 27 December 2026 audit. Run after check_standards.py."""
import csv
from collections import Counter, defaultdict
from pathlib import Path
import hashlib
import json

from section_integrals import independent, radius_check

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "verification"
DOCS = {
    "19771": ("ГОСТ 19771-93", "4294852/4294852657"),
    "19772": ("ГОСТ 19772-93", "4294852/4294852656"),
    "8278": ("ГОСТ 8278-83", "4294852/4294852736"),
    "8281": ("ГОСТ 8281-80", "4294852/4294852735"),
    "26020": ("ГОСТ 26020-83", "4294852/4294852643"),
    "32931": ("ГОСТ 32931-2015", "4293757/4293757104"),
    "8732": ("ГОСТ 8732-78", "4294848/4294848699"),
    "aschm": ("СТО АСЧМ 20-93", "4294849/4294849529"),
}

# Visual reading of the printed copies. Retain the original HTML value alongside it.
PRINT = {
    ("26020", "35Ш1", "A"): 95.67,
    ("aschm", "18Б2", "A"): 23.95,
    ("aschm", "45Б2", "ix"): 18.59,
    ("aschm", "50Б2", "A"): 101.27,
    ("8278", "100×50×3 · Т1", "x0"): 1.39,
    ("8278", "140×60×3 · Т1", "Iy"): 25.89,
    ("8278", "140×80×4 · Т1", "Wy"): 13.17,
    ("8278", "148×25×4 · Т1", "ix"): 4.96,
    ("8278", "170×70×5 · Т1", "Wx"): 72.74,
    ("8278", "120×50×3 · Т2", "Ix"): 131.86,
    ("8278", "250×60×4 · Т2", "Wx"): 90.74,
    ("8278", "310×100×6 · Т2", "Ix"): 3885.79,
    ("8278", "310×100×6 · Т2", "Wx"): 250.70,
    ("8281", "80×60×40×3 · Т1", "Imax"): 52.56,
    ("8281", "50×50×25×3 · Т2", "A"): 3.35,
    ("8281", "80×80×50×4 · Т2", "Imax"): 86.08,
    ("8281", "270×90×72×8 · Т2", "x0"): 1.94,
    ("19772", "115×65×5 · Т1", "A"): 8.55,
    ("19772", "120×100×8 · Т1", "m"): 7.89,
    ("8732", "480×63", "m"): 647.88,
}
# Additional fields outside the initial selection. Original tangent values read on p. 5.
TANGENTS = {"105×100×3 · Т1": .19, "120×100×8 · Т1": .41, "152×100×5.5 · Т2": .47}
EXTRA = {("120×6 · Т1", "A"), ("100×6 · Т2", "Imin"), ("115×65×5 · Т2", "Imin")}
OVERHANGS = {"40×2.5 · Т1": 13.1, "85×35×4 · Т1": 4.2, "85×67×4 · Т2": 14.3}
DIM = "Ошибка размеров"
FIX = "Официальная поправка"
PRINTED = "Противоречие в таблице"
GEOM = "Расхождение с геометрией"
RANGE = "Радиус не объясняет разницу"
COPY = "Различие копий"
ROUND = "Округление"
LAST = "Последний разряд"
OTHER = "СТО · различие копий"
UNITS = {"A": "см²", "m": "кг/м", "tan": "—", "n": "—", "n₂": "—"}
HEAD = ["Документ", "Таблица", "Профиль, мм", "Поле", "Ед.", "HTML", "Печать", "Контроль",
        "Статус", "Обоснование", "Страница PDF", "PDF", "Электронная таблица", "Отбор"]


def fmt(x):
    return f"{x:.6f}".rstrip("0").rstrip(".").replace(".", ",")


def page(doc, name, index):
    if doc in ("8278", "8281"):
        cuts = [60, 120, 173, 233, 291] if doc == "8278" else [29, 58, 93]
        return 2 + sum(index >= c for c in cuts)
    if doc == "32931":
        if name.count("×") == 1:
            return 17 if index < 19 else 18 + (index-19)//38
        # The two unconstructible rows in table Б.1 were omitted in the catalogue.
        index += (index >= 31) + (index >= 80)
        return 29 if index < 19 else 30 + (index-19)//35
    if doc == "8732":
        return {"21.3×2.8": 3, "26.9×8": 3, "152×22": 6, "480×63": 8, "508×50": 8}[name]
    return {"19771": 4, "19772": 5, "26020": 2 if name == "10Б1" else 3,
            "aschm": 6 if name == "18Б2" else 7}[doc]


def angle(name, field, p, a):
    dims = name.split()[0]
    if field in ("n", "n₂"):
        if dims == "85×67×4":
            return PRINTED, "По строке n₁ − n₂ = 17,8 − 14,3 = 3,5. Из размеров (85 − 67)/4 = 4,5 при любом общем радиусе."
        return PRINTED, f"По обозначениям стандарта {field} = (b − S − R)/S. Напечатанное значение требует R больше {fmt(a['R'])} мм."
    if dims in ("55×3", "100×7", "120×5"):
        h, t = map(float, dims.split("×"))
        bound = t*(h**3 - (a["R"]+t)**3)/30000
        assert p["Ix1"] < bound
        if dims == "100×7" and field == "imin":
            return PRINTED, "По самой строке √(42,62 / 13,13) = 1,802 см, что исключает 1,30. По контуру отличаются и сами моменты."
        if dims == "120×5" and field in ("m", "A"):
            return PRINTED, "11,20 × 0,785 = 8,792 кг/м при напечатанных 11,10. Для b = 120, S = 5, R = 10 площадь 11,481748 см²."
        return PRINTED, (f"Один прямой участок даёт Iₓ₁ ≥ {fmt(bound)} см⁴ при любом R ≤ {fmt(a['R'])} мм. "
                         f"Для всей строки напечатано Iₓ₁ = {fmt(p['Ix1'])}. Контроль остальных полей дан при Rmax.")
    if dims == "120×100×8":
        if field == "m":
            return FIX, "ИУС № 9-2016, лист 3 PDF. Масса исправлена на 12,88 кг/м. Поправка охватывает только эту графу."
        return PRINTED, ("239,47 + 153,18 = 392,65, а 205,56 + 30,59 = 236,15 см⁴. "
                         "Главные моменты и старая масса воспроизводятся у 130×80×5 с R = 7 мм. Возможна вставка части другой строки.")
    if dims == "147×125×8":
        return PRINTED, ("Суммы 751,14 и 1 447,58 см⁴ несовместимы. В графах Iₓ₁ и Iᵧ₁ стоят 623,81 и 127,32, "
                         "близкие к главным моментам. 523,53 близко к Iᵧ₁. Указанные 10,26 см равны 14,7 − 4,44.")
    if field == "tan":
        if dims == "105×100×3":
            return PRINTED, "Из напечатанных моментов tg α = √[(103,23 − 67,66)/(103,23 − 60,12)] ≈ 0,908. Возможна перестановка цифр."
        raise ValueError(name)
    if dims in ("80×6", "70×4", "120×6") and field == "A":
        return PRINTED, f"При F = {fmt(p['A'])} должно быть {fmt(.785*p['A'])} кг/м. В таблице {fmt(p['m'])} кг/м."
    if dims in ("60×40×3", "40×25×2.5"):
        return PRINTED, f"Перенос оси по строке даёт Iₓ + F y₀² = {fmt(p['Ix']+p['A']*p['y0']**2)} см⁴."
    if dims in ("110×90×5", "152×100×5.5", "40×2.5", "100×6", "115×65×5"):
        return PRINTED, (f"Сумма осевых моментов {fmt(p['Ix']+p.get('Iy',p['Ix']))} см⁴, "
                         f"главных {fmt(p['Imax']+p['Imin'])} см⁴. Расхождение больше погрешности записи.")
    if dims == "80×4":
        return PRINTED, "Из самой строки iₓ = √(38,65 / 6,03) ≈ 2,532 см."
    return GEOM, "Расчёт при предельном радиусе. Отличие само по себе не доказывает ошибку в конкретной ячейке."


def contradiction(doc, name, p):
    """Test disjoint intervals allowing an entire unit of the last place on either side."""
    if doc not in ("8278", "8281", "32931"):
        return ""
    dims = list(map(float, name.split()[0].split("×")))
    h, b = dims[:2]
    if doc == "32931":
        h, b = (dims[1], h) if len(dims) == 3 else (h, h)
    h, b = h/10, b/10
    tol = .01
    mass_tol = .001 if doc == "32931" and len(dims) == 3 and p["m"] < 10 else .01
    if abs(.785*p["A"]-p["m"]) > .785*tol + mass_tol + 1e-8:
        return f"По таблице 0,785 F = {fmt(.785*p['A'])} кг/м, напечатано {fmt(p['m'])} кг/м."
    if "Imax" in p:
        s1, s2 = p["Ix"]+p["Iy"], p["Imax"]+p["Imin"]
        if abs(s1-s2) > .040001:
            return f"Iₓ + Iᵧ = {fmt(s1)}, сумма главных моментов {fmt(s2)} см⁴."
    for axis, dim, offset in [("x", h, "y0"), ("y", b, "x0")]:
        if "W"+axis not in p:
            continue
        i, w = p["I"+axis], p["W"+axis]
        e = max(p[offset], dim-p[offset]) if offset in p else dim/2
        de = tol if offset in p else 0
        if abs(i-w*e) > tol*(1+e) + de*(w+tol) + 1e-8:
            return f"I{axis} = {fmt(i)} см⁴. Из W{axis} и крайней координаты следует {fmt(w)} × {fmt(e)} = {fmt(w*e)} см⁴."
    for axis in ("x", "y", "max", "min"):
        if "i"+axis not in p:
            continue
        r, i, a = p["i"+axis], p["I"+axis], p["A"]
        if abs(i-a*r*r) > (a+tol)*(r+tol)**2-a*r*r+tol+1e-8:
            return f"I{axis} = {fmt(i)} см⁴, а F × i{axis}² = {fmt(a*r*r)} см⁴."
    return ""


def diagnosis(doc, name, field, p, a, value):
    if (doc, name, field) in PRINT and not (doc == "19772" and field == "m"):
        return (OTHER if doc == "aschm" else COPY), "Значение в PDF согласуется с расчётом. В электронной таблице другая запись."
    if doc == "26020":
        return PRINTED, "Iₓ = Wₓ h/2 = 34,2 × 5 = 171 см⁴. Другая публикация даёт 171. Различие есть уже в печатной копии."
    if doc == "8732":
        d, t = map(float, name.split("×"))
        return PRINTED, f"Примечание 2 к таблице 1 даёт 0,02466 S(D − S) = {fmt(.02466*t*(d-t))} кг/м. Контроль по точной площади."
    if name == "160×40×5 · Т2" and doc == "8278":
        return PRINTED, "Девять значений повторяют 160×50×5 той же таблицы. Две полки короче на 10 мм, площадь меньше ровно на 1 см²."
    if doc.startswith("197") and (name, field) in {
        ("50×4 · Т1", "Imin"), ("80×6 · Т1", "Imin"),
        ("32×25×2.5 · Т1", "Iy"), ("152×100×5.5 · Т2", "tan"),
    }:
        h, *rest = map(float, name.split()[0].split("×"))
        b = rest[0] if len(rest) == 2 else h
        radius_check(h, b, rest[-1], a["R"], field, p[field])
        direction = "меньше" if field == "tan" else "больше"
        return RANGE, (f"При любом внутреннем R от 0 до {fmt(a['R'])} мм результат {direction} напечатанного "
                       "более чем на 0,01. Проверено для постоянной толщины и кругового сгиба.")
    if name in ("50×48×15×3 · Т1", "50×48×15×3 · Т2", "90×80×50×4 · Т1", "90×80×50×4 · Т2"):
        h, b, short, t = map(float, name.split()[0].split("×"))
        radius_check(h, b, t, a["R"], "Iy", p["Iy"], short)
        return RANGE, (f"При любом общем внутреннем R от 0 до {fmt(a['R'])} мм расчётный Iᵧ выше табличного "
                       "более чем на 0,01 см⁴. Суммы моментов согласованы. Первопричина не установлена.")
    if doc == "32931" and name == "20×0.9" and field == "Wx":
        return PRINTED, "При высоте 2 см Wₓ численно равен Iₓ. В строке 0,42 и 0,40. Даже при усечении обоих значений разность 0,02 невозможна."
    if name == "50×35×2.5":
        return PRINTED, "При наружном радиусе 3,75 вместо 5 мм воспроизводятся F и моменты в пределах 0,01. Масса 3,094 не согласуется даже с F × 0,785 = 3,05365."
    if name.startswith("30×") and name.count("×") == 1 and doc == "32931":
        assert p["m"] == p["A"]
        return PRINTED, "В семи строках масса численно повторяет площадь. По приложению Е массу получают умножением F на 0,785."
    if name.startswith("28×25×") and field in ("Ix", "Wx", "Iy"):
        return PRINTED, "В четырёх строках числа в графах Iₓ, Wₓ, Iᵧ близки соответственно к Wₓ, Iᵧ, Iₓ. Связь Iₓ = Wₓ × 1,25 нарушена."
    if name.startswith("40×15×"):
        return PRINTED, "Wᵧ должен равняться Iᵧ / 2. Напечатанное Wᵧ повторяет Iₓ. У первых двух толщин масса также почти повторяет Iₓ."
    if name.startswith("40×20×"):
        return PRINTED, "Площади повторяют значения для 35×20 при тех же толщинах. Переход к 40×20 добавляет 2 × 5 × S мм². Масса не согласуется с F."
    if name == "90×40×7":
        return PRINTED, "Iᵧ / 4,5 = 27,944 см³ при Wᵧ = 29,30. Площадь и масса соответствуют радиусу 10,5 вместо 14 мм, но это не объясняет всю строку."
    if name.startswith("120×") and name.endswith("×8") and doc == "32931":
        return PRINTED, contradiction(doc, name, p) + " При одном радиусе все поля строки воспроизвести нельзя."
    if doc.startswith("197") and field in ("tan", "n", "n₂"):
        return angle(name, field, p, a)
    delta = abs(value - p[field])
    digit = .001 if doc == "32931" and field == "m" and name.count("×") == 2 else .01
    if delta <= digit / 2:
        return ROUND, "Совпадает после округления до числа знаков в таблице."
    if delta <= digit:
        return LAST, "Разность в пределах единицы последнего разряда. Возможно усечение. Ошибка не установлена."
    if doc.startswith("197"):
        return angle(name, field, p, a)
    if proof := contradiction(doc, name, p):
        return PRINTED, proof
    if doc == "32931":
        return GEOM, "Расхождение при радиусе таблицы и постоянной толщине. Не установлено, какой исходный параметр использовали составители."
    return GEOM, "Две проверки геометрии совпали при Rmax. Однозначно указать ошибочную ячейку по связям внутри строки нельзя."


def report():
    snapshot = ROOT / "target/standards/checks.csv"
    # Page breaks and overrides are tied to the exact comparison that was reviewed.
    raw = snapshot.read_text(encoding="utf-8-sig")
    if hashlib.sha256(raw.encode()).hexdigest() != "d04fce02287bed83906633687f8689e9fc34cf28dcc2b29c7010fbe420e271e3":
        raise ValueError("Comparison changed. Recheck the page map and the transcribed cells before publishing.")
    analytic = independent()
    fields = defaultdict(dict)
    index = Counter()
    ordinal = {}
    stats = defaultdict(list)
    with snapshot.open(encoding="utf-8-sig") as file:
        reader = csv.reader(file, delimiter=";")
        next(reader)
        for key, name, f, reference, value, delta in reader:
            if (key, name) not in fields:
                ordinal[key, name] = index[key]
                index[key] += 1
            fields[key, name][f] = float(reference), float(value), abs(float(delta)) > 1
            if (key, name) in analytic:
                stats[key].append(abs(float(value)/analytic[key,name][f] - 1))
    assert len(fields) == 4085 and len(analytic) == 1771
    assert sum(map(len, stats.values())) == 11937
    for key, errors in stats.items():
        print(key, len(errors), max(errors))
        assert max(errors) < 1e-8
    for name in TANGENTS:
        key = "gost-19772-93-angle-bent-unequal"
        fields[key, name]["tan"] = None, analytic[key,name]["tan"], False
    for name in OVERHANGS:
        b, t = map(float, name.split()[0].split("×")[-2:])
        eq = name.startswith("40×")
        key = "gost-19771-93-angle-bent-equal" if eq else "gost-19772-93-angle-bent-unequal"
        n = (b-t-analytic[key, name]["R"])/t
        fields[key, name]["n" if eq else "n₂"] = None, n, False
    output = []
    for (key, name), data in fields.items():
        doc = key.split("-")[1]
        p = {f: PRINT.get((doc, name, f), r) if r is not None else
             (TANGENTS[name] if f == "tan" else OVERHANGS[name])
             for f, (r, _, _) in data.items()}
        for f, (ref, value, flagged) in data.items():
            if not flagged and ref is not None and (doc, name, f) not in PRINT and not (
                    doc.startswith("197") and (name, f) in EXTRA):
                continue
            title, path = DOCS[doc]
            num = page(doc, name, ordinal[key,name])
            table = name.split(" · Т")[-1] if " · Т" in name else "1"
            if doc == "32931":
                table = "А.1" if name.count("×") == 1 else "Б.1"
            unit = UNITS.get(f, {"I": "см⁴", "W": "см³"}.get(f[0], "см"))
            status, reason = diagnosis(doc, name, f, p, analytic.get((key, name)), value)
            if status == FIX:
                num = 3
            output.append([title, table, name.split()[0].replace(".", ","), f if f != "tan" else "tg α",
                           unit, fmt(ref) if ref is not None else "", fmt(p[f]), fmt(value),
                           status, reason, num, f"https://files.stroyinf.ru/Data2/1/{path}.pdf#page={num}",
                           f"https://meganorm.ru/Data2/1/{path}.htm", ">1 %" if flagged else "Дополнительно"])
    assert sum(r[-1] == ">1 %" for r in output) == 359
    for profile, field, printed, control, num, proof in [
        ("30×10×3", "2R", "12", "≤ 10", 30, "Наружные дуги радиусом 6 мм не помещаются на стороне 10 мм. В каталог не включено."),
        ("40×15×4", "2R", "16", "≤ 15", 31, "Наружные дуги радиусом 8 мм не помещаются на стороне 15 мм. В каталог не включено."),
        ("100×60×6,5…7", "A, ширина", "100", "≈ 110", 38, "Восстановление по 20 Iᵧ/Wᵧ даёт 110,00 и 110,00 мм. Предыдущая страница заканчивается типоразмером 110×60."),
        ("180×40×3…7", "A, ширина", "180", "≈ 160", 40, "Для первой группы на листах 40–41 из 20 Iᵧ/Wᵧ получается 160 мм. У строки S = 3 имеем 20 × 315,90 / 39,49 ≈ 160."),
        ("350×150×1", "S", "1", "≈ 11", 50, "Между 10,5 и 11,5 мм. При R = 33 мм и S = 11 мм площадь 99,97 см². При S = 1 мм даже без скруглений площадь меньше 10 см²."),
    ]:
        path = DOCS["32931"][1]
        output.append([DOCS["32931"][0], "Б.1", profile, field, "мм", printed, printed, control,
                       DIM, proof, num, f"https://files.stroyinf.ru/Data2/1/{path}.pdf#page={num}",
                       f"https://meganorm.ru/Data2/1/{path}.htm", "Геометрия"])
    print(Counter(r[8] for r in output))
    return output


if __name__ == "__main__":
    result = report()
    result.sort(key=lambda r: (r[8] != FIX, not r[0].startswith("ГОСТ 197"), r[0], r[1]))
    for filename, rows in [
        ("gost_audit.csv", result),
        ("gost_register.csv", [r for r in result if r[8] in (FIX, PRINTED, DIM)]),
    ]:
        with (OUT / filename).open("w", encoding="utf-8-sig", newline="") as file:
            writer = csv.writer(file, delimiter=";", lineterminator="\n")
            writer.writerow(HEAD)
            writer.writerows(rows)

    page_path = OUT / "gost_register.html"
    assert len({tuple(r[:3]) for r in result if r[8] == PRINTED}) == 128
    assert len(result) == 375
    start, body = page_path.read_text(encoding="utf-8").split("const data=", 1)
    _, end = body.split(";\nconst $=", 1)
    payload = json.dumps(result, ensure_ascii=False, separators=(",", ":")).replace("<", "\\u003c")
    page_path.write_text(start+"const data="+payload+";\nconst $="+end, encoding="utf-8", newline="\n")
