"""Generate the standalone Russian summary from the three local CSV files."""
import csv
from html import escape
from math import hypot, sqrt
from pathlib import Path

HERE = Path(__file__).parent


def read(suffix, folder="."):
    with (HERE / folder / f"limits{suffix}.csv").open(encoding="utf-8-sig") as file:
        return [{k: (v if k in ("case", "status", "version") else float(v) if v else None)
                 for k, v in row.items()} for row in csv.DictReader(file, delimiter=";")]


def key(row):
    return row["case"], row["parameter"], row["n_target"]


def fmt(x, digits=6):
    if x is None:
        return "—"
    if isinstance(x, str):
        return escape(x)
    return f"{x:,.{digits}f}".rstrip("0").rstrip(".").replace(",", " ").replace(".", ",") if digits else str(int(x))


def table(title, cols, rows):
    heads = "".join(f"<th>{escape(c)}</th>" for c in cols.split("|"))
    body = "".join("<tr>" + "".join(f"<td>{fmt(x)}</td>" for x in row) + "</tr>" for row in rows)
    return f'<h3>{title}</h3><div class="scroll"><table><thead>{heads}</thead><tbody>{body}</tbody></table></div>'


def cerr(a, b):
    def c(r):
        return r["Cyy"], r["Czz"], sqrt(2)*r["Cyz"]
    return 100*hypot(*(x-y for x, y in zip(c(a), c(b))))/hypot(*c(b))


def delta(a, b):
    return (a/b-1)*100


def pct(a, field):
    return delta(a[field], ref[key(a)][field])


data = read("")
direct = {key(r): r for r in read("_direct")}
ref = {key(r): r for r in read("_reference")}
assert len(data) == 101 and len(direct) == 10 and len(ref) == 24


def select(case, n=None):
    return [r for r in data if r["case"] == case and (not n or r["n_target"] == n)]


def thin():
    for row in data:
        if row["case"] not in ("square", "ring") or row["n_target"] != 5000:
            continue
        d = direct.get(key(row))
        name = "Кольцо" if row["case"] == "ring" else "Коробка"
        status = row["status"]
        value = row["It"] if status == "ok" else "Лимит сетки" if "уточнения" in status else "Нет сходимости"
        yield (name, row["parameter"], row["elements"], value,
               (d["It"] or "Лимит сетки") if d else None, row["It_ref"], row["It_pct"],
               pct(row, "It") if key(row) in ref else None, row["ky"])


def rot():
    for r in select("rotation"):
        if r["parameter"]:
            yield [r[k] for k in ("n_target", "parameter", "C_error_pct", "As_error_pct", "center_error")]


def small():
    for r in select("ellipse"):
        if r["parameter"] in (0, .0001):
            yield [r[k] for k in ("parameter", "n_target", "sides", "elements", "Iomega_ref", "Iomega", "Iomega_pct")]


def contacts():
    for r in select("parts"):
        if key(r) in ref:
            yield (r["parameter"], r["n_target"], r["ky"], r["kz"], r["It_pct"],
                   r["C_error_pct"], pct(r, "It"), cerr(r, ref[key(r)]))



before = {key(r): r for r in read("", "before")}
curves = read("_curves")
old_curves = {(r["delta"], r["n_target"]): r for r in read("_curves", "before")}
tips = {(r["parameter"], r["division"]): r for r in read("_tips")}
assert len(curves) == len(old_curves) == 12 and len(tips) == 10
assert sum(r["status"] == "ok" for r in data) == 97
assert all(r["status"] == "ok" for r in select("parts") if r["parameter"] > 0)


def recovered():
    for r in data:
        if r["case"] not in ("ring", "square") or r["n_target"] != 5000 or r["parameter"] > .1:
            continue
        d = direct[key(r)]
        def status(item):
            if item["status"] == "ok":
                return item["It"]
            return "Предел сетки" if "уточнения" in item["status"] else "Нет сходимости"
        yield ("Кольцо" if r["case"] == "ring" else "Коробка", r["parameter"],
               status(before[key(r)]), status(r), r["elements"], status(d),
               f'{r["residual"]:.2e}' if r["residual"] is not None else None)


def adaptive():
    for r in curves:
        a = old_curves[r["delta"], r["n_target"]]
        iw = r["Iomega_ref"]
        def error(x):
            return abs(delta(x["Iomega"], iw)) if iw else None
        yield (r["delta"], r["n_target"], a["elements"], r["elements"], iw, a["Iomega"],
               r["Iomega"], error(a), error(r))


def seams():
    for r in select("parts", 5000):
        length = r["parameter"]
        a = before[key(r)]
        b, c = tips[length, 32], tips[length, 128]
        yield (length, a["elements"], r["elements"], cerr(a, c), cerr(r, c),
               cerr(b, c), cerr(ref[key(r)], c), a["ky"], r["ky"])


page = """<!doctype html><html lang="ru"><meta charset="utf-8">
<meta name="viewport" content="width=device-width,initial-scale=1">
<title>RConcrete Sections · Повторная проверка</title>
<style>
*{box-sizing:border-box}body{margin:0 auto;max-width:1160px;padding:24px;color:#15304a;background:#f3f6f9;font:16px/1.5 "Segoe UI",sans-serif}
header,section{border:1px solid #d5e0e8;background:white;border-radius:12px;padding:clamp(16px,3vw,34px);margin-bottom:20px}
header{background:#102e48;color:white}header p{color:#d2e7ec}header b{color:#74ead1;font-size:14px;letter-spacing:1px}
h1,h2,h3{line-height:1.2;margin:0 0 14px}h1{font-size:clamp(25px,4vw,36px);margin-top:15px}h2{font-size:24px}h3{margin:24px 0 8px;font-size:17px}
nav{display:flex;flex-wrap:wrap;gap:12px}nav a{color:white;background:#234b63;border-radius:6px;padding:6px 12px;text-decoration:none}
.scroll{overflow:auto}table{width:100%;border-spacing:0;border-bottom:1px solid #dae4ed;font-variant-numeric:tabular-nums;font-size:14px}
td,th{text-align:right;padding:8px;white-space:nowrap}th{background:#e5eff5}th:first-child,td:first-child{text-align:left}
tbody tr:nth-child(even){background:#f4f8fa}tbody tr:hover{background:#ddf6f0}a{color:#056859}p{max-width:96ch}p:last-child{margin-bottom:0}
aside{background:#e6f7f2;border-left:4px solid #00816a;padding:14px;margin:14px 0}aside.warn{background:#fff5e3;border-color:#c28219}
summary{cursor:pointer;color:#006e65;font-weight:600;margin-top:16px}
@media print{body{padding:0;background:white;font-size:11pt}nav{display:none}header{color:#102e48;background:white}header p,header b{color:inherit}section{break-before:page;border:0;padding:0}section:first-of-type{break-before:auto}table{font-size:9pt}td,th{padding:4px}.scroll{overflow:visible}tr,h3{break-inside:avoid}h3{break-after:avoid}}
</style>
<header><b>RCONCRETE SECTIONS · 0.1.3</b><h1>Кручение и сдвиг на предельных геометриях</h1>
<p>Сравнение с 0.1.2 · 101 основной случай, 12 расчётов по кривым, 10 проверок прямым решателем и 34 независимых расчёта в sectionproperties 3.7.3. Все размеры в мм, Iₜ в мм⁴, Iω в мм⁶.</p>
<nav><a href="before/limits.html">До изменений</a><a href="#audit">S-04 и поворот</a><a href="#thin">Тонкие стенки</a><a href="#small">Малые Iω</a><a href="#parts">Короткий стык</a></nav></header>
<section id="audit"><h2>Проверка кэша и поворота</h2>
<p>В каждом из 119 профилей с дополнительными размерами изменили имя параметра, сохранив значения и их порядок. До исправления все 119 получили запись исходного профиля. Теперь построение геометрии и чтение кэша используют общую проверку. Ни один некорректный профиль не получил готовых характеристик.</p>
<aside>Уголок 100×63×8, ν = 0,3. После поворота и переноса на (70, 25) проверили матрицу податливости C′ = R C Rᵀ, площади сдвига, коэффициенты κ и координаты центра сдвига. Все восемь проверок прошли.</aside>
""" + table("Сравнение с преобразованием исходного решения", "Цель, КЭ|Угол, °|ΔC, %|Макс. ΔAₛ, %|Смещение центра, мм", rot()) + """
<p>ΔC — норма Фробениуса разности матриц, делённая на норму эталона. Контролируется в том числе смешанный член. Смещение центра приведено относительно ожидаемого положения.</p></section>
<section id="thin"><h2>01 · Тонкостенные замкнутые сечения</h2>
<p>Кольцо Ø100 и коробка 100×100 с острыми углами, ν = 0,3. В основной серии задано 5 000 КЭ. Число полученных КЭ зависит от формы. Для кольца сравниваем результат МКЭ с точной формулой π(D⁴ − d⁴)/32, для коробки — с тонкостенным приближением Бредта t(100 − t)³.</p>
""" + table("Предельные стенки · Iₜ при цели 5 000 КЭ", "Форма|t|Было|Стало|Факт. КЭ|Прямой метод|Невязка", recovered()) + """
<p>При отказе итерационного метода выполняется попытка решения с разложением Холецкого. Проверка относительной невязки до 10⁻⁹ обязательна для обоих методов.</p>
""" + table("Влияние толщины стенки", "Форма|t|Факт. КЭ|Iₜ МКЭ|Iₜ прямой|Ориентир|Δ, %|Δ к SP, %|κy", thin()) + """
<p>Δ относится к основному решателю. SP — независимая сетка sectionproperties. Прочерк означает отсутствие сравнения или результата. Отклонение от приближения Бредта включает погрешность самой формулы.</p>
<aside class="warn">При t = 0,1 у коробки и при t = 0,05 у обеих форм автоматическое переключение восстановило все три расчёта. При t = 0,01 построение сетки прервалось до решения системы и при цели 5 000, и при 200 КЭ.</aside>
""" + table("Кольцо со стенкой 1 мм при разных разбиениях каждой окружности", "Сторон|Факт. КЭ|Iₜ|Δ к точному, %", ([r[k] for k in ("sides", "elements", "It", "It_pct")] for r in select("ring_polygon"))) + """
<p>Уточнение окружностей с 72 до 576 сторон уменьшило отклонение примерно в 74 раза при близком числе КЭ.</p></section>
<section id="small"><h2>02 · Сходимость при малом Iω</h2>
<p>Открытый уголок 100×100 без скруглений. Для сравнения с нормированной депланацией в sectionproperties задано ν = 0. Для толщин 1–5 мм наибольшее расхождение по Iω меньше 0,000214 %.</p>
""" + table("Сравнение с sectionproperties", "t|Цель, КЭ|Факт. КЭ|Iω|Iω SP|ΔIω, %|ΔIₜ, %",
            ((r["parameter"], r["n_target"], r["elements"], r["Iomega"], ref[key(r)]["Iomega"],
              pct(r, "Iomega"), pct(r, "It")) for r in select("angle") if key(r) in ref)) + """
<p>Для проверки вблизи нуля взят сплошной эллипс с полуосями a = 50 и b = 50(1 − δ). Это вспомогательная проверка интеграла квадрата депланации. Аналитическое значение равно πa³b³/24 · [(a² − b²)/(a² + b²)]². Для круга оно равно нулю, поэтому сравниваем абсолютный остаток.</p>
""" + table("Эллипс, заданный кривой · Iω, мм⁶", "δ|Цель|КЭ до|КЭ после|Аналитика|Было|Стало|Ошибка до, %|После, %", adaptive()) + """
<aside>На эллипсе при δ = 0,0001 и цели 10 000 КЭ отклонение снизилось с 5,79 % до 0,00149 %. Число элементов может превысить ориентир, поскольку увеличилось число точек на границе.</aside>
<p>Следующий контроль передаёт программе явные многоугольники. Их рёбра остаются отрезками. На круге значения интеграла меньше 0,0000005 мм⁶ отображаются как ноль.</p>
""" + table("Независимое изменение сетки и контура", "δ|Цель, КЭ|Сторон|Факт. КЭ|Аналитика|МКЭ, мм⁶|ΔIω, %", small()) + """
<aside class="warn">При δ = 0,0001 на контуре из 144 сторон переход с 5 000 до 10 000 КЭ увеличил отклонение с 0,52 до 5,79 %. При 576 сторонах и 5 000 КЭ оно составило около 0,006 %. При проверке сходимости нужно уточнять и контур. Числа меньше 0,0000005 мм⁶ в таблице округлены до нуля.</aside>
</section>
<section id="parts"><h2>03 · Составное сечение с короткой общей гранью</h2>
<p>Два прямоугольника 50×100 со смещением вдоль общей стороны на 100 − L. Для каждой длины L сравнили два способа задания одной области в библиотеке и независимый расчёт объединённой фигуры в sectionproperties. Везде ν = 0,3.</p>
""" + table("Сдвиг при цели 5 000 КЭ · отклонения ΔC в %", "L|КЭ до|КЭ после|До к SP₁₂₈|После к SP₁₂₈|SP₃₂ к SP₁₂₈|SP к SP₁₂₈|κy до|κy после", seams()) + """
<aside>На сетке с целью 5 000 КЭ отклонение от SP₁₂₈ уменьшилось на всех пяти стыках. Максимум по пяти длинам снизился с 1,875 % до 0,2063 %. Для стыка 1 мм отклонение стало 0,0355 % при расхождении самих контрольных сеток 0,0568 %.</aside>
<p>В двух дополнительных расчётах SP узлы на внешних гранях поставлены в L/32 и L/128 от обоих концов контакта. SP₁₂₈ — уточнённый численный ориентир. Столбец SP₃₂ к SP₁₂₈ показывает его чувствительность к дальнейшему сгущению. Ниже сохранено сравнение с исходной автоматической сеткой SP и единым контуром без шва.</p>
""" + table("Две части относительно единого контура и SP", "L|Цель, КЭ|κy|κz|ΔIₜ, %|ΔC, %|ΔIₜ к SP, %|ΔC к SP, %", contacts()) + """
<aside>Все положительные длины общей грани, включая 0,001 мм, прошли расчёт. Точечный контакт и зазор 0,01 мм отклонены.</aside>
<p>При двух отдельных контурах учитывается фактическая длина общей грани. На объединённом контуре внутренний шов отсутствует. Максимальное расхождение ΔC с единым контуром на трёх сетках выросло с 0,2463 % до 3,191 % (стык 1 мм, цель 1 250 КЭ). С обычной сеткой SP максимум при целях 5 000 и 10 000 КЭ вырос с 0,659 % до 1,813 %. При оценке точности важна сходимость контрольного решения у концов стыка.</p>
<h3>Координаты стыка</h3>
<p>Для двух половин квадрата 100×100 при смещении на ±10⁻¹⁴ мм сохранено решение целого сечения в пределах допуска теста. Зазор и наложение 10⁻⁶ мм отклонены. Для зеркальной пары уголков из RCS дополнительно проверены площадь, симметрия и возможность совместного расчёта.</p>
<h3>Методика и исходные результаты</h3>
<p>Основная серия дала 97 решений, 2 ожидаемых отказа по геометрии и 2 отказа при построении сетки. Расчёты прямым методом приведены отдельно. Число КЭ в таблицах задано ориентировочно. Для сравнения с SP сетки создавались независимо.</p>
<p>Для разреженного решения в SP использована перестановка MMD_AT_PLUS_A в SuperLU с порогом 10⁻⁵. В пяти контрольных расчётах уголков отклонение по Iₜ от стандартного варианта SP не превысило 0,00000047 %. Сравнения показывают расхождения конкретных реализаций. Они не задают гарантированную погрешность для произвольной формы.</p>
<p><a href="limits.csv">Основная серия</a> · <a href="limits_direct.csv">Прямой метод</a> · <a href="limits_reference.csv">sectionproperties</a> · <a href="limits_tips.csv">Уточнение стыков</a> · <a href="limits_curves.csv">Кривые</a></p>
<p><a href="https://ae.iitm.ac.in/~nidish/courses/as3020/files/f25/as3020_mod5_v7.pdf#page=54">Тонкостенное приближение</a> · <a href="https://annamalaiuniversity.ac.in/studport/download/engg/mech/learning/SOM%20Solid%20Mechanics.pdf#page=27">Кручение эллипса</a></p>
</section></html>"""
(HERE / "limits.html").write_text(page, encoding="utf-8", newline="\n")
