"""Generate a self-contained printable HTML comparison from the two result files."""
import csv
from html import escape
from pathlib import Path
from statistics import median

root = Path(__file__).parent


def read(name):
    with (root / name).open(encoding="utf-8-sig") as f:
        return list(csv.DictReader(f, delimiter=";"))


def num(x, pct=False):
    if x is None or x == "":
        return "—"
    if pct:
        return f"{float(x):+.4f}".replace(".", ",")
    v = float(x)
    return f"{v:,.{max(2, 6-len(str(int(abs(v)))))}f}".replace(",", " ").replace(".", ",")


def table(headers, data):
    return '<div class="scroll"><table><thead><tr>' + ''.join(
        f'<th>{v}</th>' for v in headers
    ) + '</tr></thead><tbody>' + ''.join('<tr>'+''.join(
        f'<td>{escape(v)}</td>' for v in line
    )+'</tr>' for line in data) + '</tbody></table></div>'


def stats(group, key):
    pool = [(abs(float(r[key])), r["name"]) for r in group if r[key]]
    value, name = max(pool)
    return f"{num(value,True)[1:]} % ({name})", num(median(v for v, _ in pool),True)[1:] + " %"


rows = read("comparison.csv")
check = read("opencs.csv")
unique = list({r["name"]:r for r in rows}.values())
assert len(unique) == 39 and len(check) == 5
groups = {"AM": "ArcelorMittal · IPE и HE", "D":"Dlubal · ГОСТ", "ST":"Staticstools · UPE"}
measures = ["Профиль", "Обозначение", "Iₜ расч.", "Iₜ справ.", "ΔIₜ, %", "Iω расч.", "Iω справ.", "ΔIω, %"]
summary = []
for k, label in groups.items():
    group = [r for r in rows if r["source"] == k]
    a, b = stats(group, "table_It_pct")
    c, d = stats(group, "table_Iw_pct")
    summary.append([label, str(len(group)), b, a, d, c])
for label, prefix in [("sectionproperties", "fem"), ("Сгущение сетки", "mesh")]:
    group = [r for r in unique if prefix == "fem" or int(r["n_fine"])]
    a, b = stats(group, prefix+"_It_pct")
    c, d = stats(group, prefix+"_Iw_pct")
    summary.append([label, str(len(group)), b, a, d, c])
html = """<!doctype html><html lang="ru"><meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="color-scheme" content="light"><title>RConcrete Sections · Проверка кручения</title>
<style>
*{box-sizing:border-box}body{max-width:1100px;margin:0 auto;padding:32px 22px 60px;
color:#183453;font:16px/1.5 "Segoe UI",sans-serif}header{border-top:5px solid #08786d;padding-top:16px;
font-weight:600;letter-spacing:1px;color:#08786d}h1{font-size:30px;margin:16px 0}
h2{font-size:22px;margin:30px 0 6px}p{margin:8px 0 14px;max-width:960px}small{color:#536e84}
a{color:#006977}nav{display:flex;flex-wrap:wrap;gap:15px;margin-bottom:16px}
.scroll{overflow:auto}table{width:100%;border-collapse:collapse;font-size:14px;
font-variant-numeric:tabular-nums}th,td{text-align:right;padding:6px 9px;white-space:nowrap;
border-bottom:1px solid #dfe7ed}th{background:#173853;color:white}td:first-child,th:first-child{text-align:left}
tbody tr:nth-child(even){background:#f2f7fa}tbody tr:hover{background:#d7f0eb}
.note{padding:10px 14px;background:#edf7f4;border-left:4px solid #08786d}
@media print{body{padding:0;font-size:10pt}nav{display:none}.scroll{overflow:visible}
table{font-size:8pt}td,th{padding:3px}th{color:#173853;border-top:1px solid}
h2,tr{break-inside:avoid}h2{break-after:avoid}.page{break-before:page}a{color:inherit}}
</style>
<header>RCONCRETE SECTIONS &nbsp; / &nbsp; 0.1.0 &nbsp; / &nbsp; 25.12.2026</header>
<h1>Проверка кручения прокатных сечений</h1>
<nav><a href="#AM">IPE и HE</a><a href="#D">ГОСТ</a><a href="#ST">Швеллеры UPE</a>
<a href="#oc">OpenCS</a><a href="#ind">Независимый МКЭ</a><a href="#mesh">Сетка</a></nav>
<p>Во всех таблицах Iₜ приведён в см⁴, Iω в см⁶. Отклонение от источника равно
100 × (расчёт / источник − 1). Для нулевого или отсутствующего эталона процент не вычисляется.
В сводке приведены абсолютные отклонения.</p>
""" + table(["Сравнение","Строк","Медиана Iₜ","Макс. Iₜ","Медиана Iω","Макс. Iω"],summary)
html += """<p class="note">Значение из сортамента зависит от принятой расчётной модели.
Например, для 10Б1 и геометрически совпадающего IPE 100 в двух справочниках указаны
0,85 и 1,16 см⁴. Для проверки реализации отдельно сопоставлены два численных решения.
Справочные данные не использованы для настройки решателя.</p>
<p>В расчёте исходная форма с радиусами. Целевое число КЭ 9600, шаг по дугам до 2,5°.
В выборке 36 позиций встроенного сортамента и 3 швеллера UPE, построенные по размерам.
Два двутавра присутствуют в обеих справочных таблицах. Для круглой трубы сгущение сетки не применяется. В последних двух строках сводки
Iω сравнивается для 36 открытых профилей.</p>"""
notes = {
    "AM": """Геометрия российского профиля совпадает с соответствующей строкой по h, b, s, t и R.
Исключён HE 180 B из-за разной толщины стенки. Iω переведён из дм⁶ в см⁶.
<a href="https://orangebook.arcelormittal.com/index.php/de/node/6">IPE</a> ·
<a href="https://orangebook.arcelormittal.com/index.php/node/16">HE</a> ·
<a href="https://orangebook.arcelormittal.com/explanatory-notes/long-products/section-properties">Формулы SCI P385, п. 3.2.6</a>.""",
    "D": """Для двутавров сопоставлены данные ГОСТ Р 57837-2017 с совпадающими размерами из ГОСТ 35087-2024.
Взят столбец Iₜ. Для уголка справочник даёт Iω = 0. В модели по площади остаётся депланация внутри толщины полок.
<a href="https://www.dlubal.com/en/cross-section-properties/ip-10-dk2-gost-r-57837-2017">IP</a> ·
<a href="https://www.dlubal.com/en/cross-section-properties/ip-30-k2-gost-r-57837-2017">К</a> ·
<a href="https://www.dlubal.com/en/cross-section-properties/l-90x6-gost-8509-93">Уголки</a>.
Ссылки могут открывать общий каталог Dlubal, используйте обозначения из таблицы.""",
    "ST": """Параметрические швеллеры с параллельными гранями. Использованы размеры из конкретных карточек Staticstools,
включая стенку 6 мм и радиус 13 мм у UPE 200. """+" · ".join(
        f'<a href="https://www.staticstools.eu/en/profile-upe/upe%2B{n}/cm">UPE {n}</a>' for n in (100,200,300)),
}
for key, label in groups.items():
    html += f'<h2 id="{key}">{label}</h2><p>{notes[key]}</p>'
    html += table(measures,[[r["name"], r["reference"], num(r["It"]), num(r["table_It"]),
        num(r["table_It_pct"], True), num(r["Iw"]), num(r["table_Iw"]), num(r["table_Iw_pct"],True)]
        for r in rows if r["source"] == key])
beams = [r for r in rows if r["source"]=="D" and r["reference"].startswith("IP")]
def midline(r):
    h,b,t = [float(r[k]) for k in ("h","b","t")]
    return t*b**3*(h-t)**2/24e6
assert all(abs(midline(r)-float(r["table_Iw"])) < 0.0051 for r in beams)
html += """<h2>Проверка модели Iω для двутавров</h2>
<p>Для симметричного двутавра по срединным линиям полок Iω = tb³(h − t)² / 24.
Суммируются вклады двух полок. Для исходных размеров в мм результат делится на 10⁶.
На всех 11 двутаврах эта формула воспроизводит столбец Dlubal с точностью округления.
В RConcrete нормированная депланация интегрируется по всей площади профиля.
Для швеллеров UPE точную причину отличия от Staticstools по одной таблице установить нельзя.</p>"""
html += table(["Профиль", "МКЭ по площади", "Срединные линии", "Dlubal", "ΔМКЭ, %"],
              [[r["name"],num(r["Iw"]),num(midline(r)),num(r["table_Iw"]),num(r["table_Iw_pct"],True)] for r in beams])
html += """<h2 id="oc">OpenCS · контроль Iₜ</h2><p>Для пяти профилей отдельно приведены
<a href="https://docs.opencs.propgs.ru/calculations/steel/">опубликованные значения МКЭ и сортамента</a>.
Для 30Б1 выбрана строка ГОСТ Р 57837-2017. Справа дан повторный расчёт с уменьшенным шагом дуг при том же ориентире 9600 КЭ.</p>"""
html += table(["Профиль","Расчёт","МКЭ OpenCS","ΔМКЭ, %","Сортамент","Δсорт., %","Шаг 1,25°","Шаг 0,625°"],
    [[r["name"],num(r["It_9600"]),num(r["OpenCS_FEM"]),num(r["dFEM_pct"],True),
      num(r["OpenCS_catalog"]),num(r["dCatalog_pct"],True),num(r["It_1.25deg"]),num(r["It_0.625deg"])] for r in check])
html += """<h2 id="ind" class="page">Независимая проверка по площади</h2>
<p><a href="https://sectionproperties.readthedocs.io/en/stable/user_guide/theory.html">sectionproperties 3.7.3</a>
использует собственную сетку и решатель. Для двутавров, UPE, уголков и прямоугольных труб контур построен заново по размерам.
Для швеллеров ГОСТ и круглой трубы передана ломаная RConcrete с шагом до 1,25°. В этих случаях проверяется решатель при общей геометрии.
Для круглой трубы RConcrete использует аналитику. Небольшие расхождения включают дискретизацию дуг.</p>"""
html += table(["Профиль","Iₜ расч.","Iₜ независ.","ΔIₜ, %","Iω расч.","Iω независ.","ΔIω, %"],
    [[r["name"],num(r["It"]),num(r["ref_It"]),num(r["fem_It_pct"],True),
      num(r["Iw"]),num(r["ref_Iw"]),num(r["fem_Iw_pct"],True)] for r in unique])
html += """<h2 id="mesh" class="page">Чувствительность к сетке</h2>
<p>Для одинакового шага по дугам 2,5° сравниваются два отдельных вызова с целевыми 2400 и 9600 КЭ.
Δ = 100 × (значение на мелкой сетке / значение на исходной − 1). Число треугольников указано фактическое.
Невязка относится к решению линейной системы. Ни она, ни изменение по сеткам не задают гарантированную погрешность.</p>"""
html += table(["Профиль","КЭ, исход.","КЭ, мелкая","КЭ, независ.","ΔIₜ, %","ΔIω, %","Невязка"],
    [[r["name"],r["n_base"],r["n_fine"],r["n_ref"],num(r["mesh_It_pct"], True),num(r["mesh_Iw_pct"], True),
      f'{float(r["residual"]):.1e}'] for r in unique if int(r["n_fine"])])
(root / "torsion.html").write_text(html+"</html>",encoding="utf-8")
