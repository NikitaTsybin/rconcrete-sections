"""Standalone HTML, no network requests when opened."""
import csv
from html import escape
from pathlib import Path
from statistics import median

root = Path(__file__).parent
with (root/"shear.csv").open(encoding="utf-8-sig") as src:
    data = list(csv.DictReader(src,delimiter=";"))
assert len(data)==49
catalog,whole,pairs,split,nu = data[:39],data[39],data[40:42],data[42:45],data[45:]
assert whole["name"]=="100×160" and all(float(r["nu"])==0.3 for r in nu)
assert all(float(r["residual"])<=1e-9 for r in data)


def fmt(v,n=6):
    return f"{float(v):.{n}f}".replace(".",",")


def table(headers,lines):
    return "<div><table><thead><tr>"+"".join(f"<th>{x}</th>" for x in headers.split("|"))+"</tr></thead><tbody>" + "".join(
        "<tr>"+"".join("<td>"+escape(str(v))+"</td>" for v in line)+"</tr>" for line in lines)+"</tbody></table></div>"


def name(r):
    return r["name"]+(" · ν 0,3" if float(r["nu"]) else "")


def summary(key):
    k = lambda r: abs(float(r[key]))
    m = max(data,key=k)
    return [fmt(median(map(k,data))),fmt(max(map(k,catalog))),fmt(k(m)),name(m)]


def kappas(rows):
    return table("Сечение|κy|κy эталон|Δy, %|κz|κz эталон|Δz, %",
        [[name(r)]+[fmt(r[k]) for k in ("ky","ref_ky","ky_pct","kz","ref_kz","kz_pct")] for r in rows])


delta = max(abs(float(r[k])-float(whole[k])) for r in split for k in ("ky","kz"))
html="""<!doctype html><html lang="ru"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>RConcrete Sections · Проверка сдвига</title>
<style>
body{font:16px/1.5 "Segoe UI",sans-serif;max-width:1070px;color:#183453;margin:auto;padding:28px 20px}
header{border-top:5px solid #08786d;padding-top:14px;letter-spacing:1px;color:#08786d;font-weight:600}
h1{font-size:30px;margin:12px 0}h2{font-size:22px;margin:28px 0 8px}p{margin:10px 0 14px}
nav{display:flex;flex-wrap:wrap;gap:12px}a{color:#006977}
div{overflow:auto}table{width:100%;border-collapse:collapse;font-size:14px;font-variant-numeric:tabular-nums}
th,td{text-align:right;padding:6px;white-space:nowrap;border-bottom:1px solid #dfe7ed}
th{background:#173853;color:white}td:first-child,th:first-child{text-align:left}
tbody tr:nth-child(even){background:#f2f7fa}tbody tr:hover{background:#d7f0eb}
.note{padding:10px 14px;background:#edf7f4;border-left:4px solid #08786d}
@media print{body{padding:0;font-size:10pt}nav{display:none}div{overflow:visible}
table{font-size:8pt}td,th{padding:3px}th{color:#173853;border-top:1px solid}
h2,tr{break-inside:avoid}h2{break-after:avoid}.page{break-before:page}a{color:inherit}}
</style>
<header>RCONCRETE SECTIONS &nbsp; / &nbsp; 0.1.1 &nbsp; / &nbsp; 25.12.2026</header>
<h1>Сдвиг и центр сдвига · 49 проверок</h1>
<nav><a href="#rect">Прямоугольники</a><a href="#pair">Двутавры</a><a href="#catalog">39 профилей</a>
<a href="#areas">Площади</a><a href="#centers">Центры и связь</a><a href="#mesh">Сетки</a></nav>
<p>Эталон для сравнения — независимый расчёт в <a href="https://sectionproperties.readthedocs.io/en/stable/user_guide/theory.html#shear-areas">sectionproperties 3.7.3</a>.
Оси x и y этой библиотеки соответствуют осям y и z RConcrete. В сводке приведены абсолютные отклонения.
В таблицах ниже Δ = 100 × (RConcrete / эталон − 1). Для центра сдвига дана длина вектора расхождения в мм.
По умолчанию ν = 0.</p>"""
html+=table("Показатель|Медиана, все|Макс., 39 профилей|Макс., все|Сечение",[
    [label]+summary(k) for label,k in [("κy, %","ky_pct"),("κz, %","kz_pct"),("Asy, %","Asy_pct"),
    ("Asz, %","Asz_pct"),("Центр, мм","sc_mm"),("Cyz, норм. %","Cyz_scaled_pct")]])
html+='<h2 id="rect">Прямоугольник 100 × 160 мм</h2>'
html+=f'<p class="note">Максимальная разность коэффициентов у разрезанного и цельного сечения равна {delta:.3e}. Для контроля по аналитике 5/6 = 0,8333333333.</p>'
html+=table("Модель|κy|κz|Asy, мм²|Asz, мм²|It, см⁴",[
    [name(r),fmt(r["ky"],10),fmt(r["kz"],10),fmt(r["Asy"],5),fmt(r["Asz"],5),fmt(float(r["It"])/1e4,5)] for r in [whole,*split]])
html+="""<p>Полная связь вдоль общей грани. В RConcrete части сохраняют отдельные треугольники и общие узлы на стыке.
В sectionproperties построена единая область. Вклады в податливость суммируются по частям при общей единичной силе.
Доли C приведены в процентах. Для разреза 40 + 60 мм вклады в Cyy непропорциональны площади.</p>"""
html+=table("Модель|Cyy₁|Cyy₂|Czz₁|Czz₂",[[name(r)]+[fmt(100*float(r["C"+a+a+j])*float(r["As"+a]),4)
    for a in "yz" for j in "12"] for r in split])
html+="""<h2 id="pair">Два двутавра 30Б1</h2><p>Рядом — полки соединены по торцам, расстояние между стенками по осям 149 мм.
Уступ — профили друг над другом, шаг по высоте 298 мм, сдвиг по горизонтали 40 мм. Сварное соединение идеализировано как непрерывная связь по всей общей грани.</p>"""
html+=kappas([next(r for r in catalog if r["name"]=="30Б1"),*pairs])
html+="""<h2>Проверка при ν = 0,3</h2>"""+kappas(nu)
html+="""<h2 id="catalog" class="page">Исходная выборка · 39 профилей</h2>
<p>36 профилей сортамента и 3 швеллера UPE по размерам предыдущей проверки кручения.
Сечения с радиусами и уклонами. Для 30У принят уклон 8 %. Для швеллеров ГОСТ и 108×4 в эталон передан контур RConcrete с шагом 1,25°, для остальных геометрия построена независимо.</p>"""+kappas(catalog)
html+='<h2 class="page" id="areas">Эффективные площади, мм²</h2>'+table(
    "Сечение|Asy|Эталон y|Δy, %|Asz|Эталон z|Δz, %",
    [[name(r)]+[fmt(r[k],5 if k.endswith("pct") else 3) for k in ["Asy","ref_Asy","Asy_pct","Asz","ref_Asz","Asz_pct"]] for r in data])
html+="""<h2 class="page" id="centers">Центр сдвига, мм, и связь осей</h2>
<p>Начало отсчёта — центр габарита. C показана без множителя 1/G.
Для устойчивой оценки при нулевой связи используется 100 × (Cyz − Cyz эталона) × √(Asy эталона × Asz эталона).</p>"""
html+=table("Сечение|ys|Эталон y|zs|Эталон z|Δ, мм|Cyz, мм⁻²|Эталон|Δ норм., %",
    [[name(r)]+[fmt(r[k],5) for k in ("ys","ref_ys","zs","ref_zs","sc_mm")]+
      [f"{float(r[k]):.4e}" for k in ("Cyz","ref_Cyz")]+[fmt(r["Cyz_scaled_pct"])] for r in data])
html+="""<h2 class="page" id="mesh">Влияние сетки</h2><p>Сравниваются два расчёта RConcrete с целевыми 2400 и 9600 треугольниками при одном шаге дуг 2,5°.
Эталон имеет свою сетку с шагом дуг 1,25°. В таблице приведены фактические числа КЭ и изменения при сгущении сетки RConcrete, отнесённые к исходным результатам.
Невязка — наибольшая из трёх по линейным системам. Сопоставление двух дискретизаций не гарантирует точность для произвольных сечений.</p>"""
html+=table("Сечение|КЭ исход.|КЭ мелкая|КЭ эталон|Δκy, %|Δκz, %|Невязка",
    [[name(r)]+[int(float(r[k])) for k in ("base_n","n","ref_n")]+[fmt(r["mesh_ky_pct"]),fmt(r["mesh_kz_pct"]),
        f"{float(r['residual']):.2e}"] for r in data])
(root/"shear.html").write_text(html+"</html>",encoding="utf-8")
