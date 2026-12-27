"""Create a local interactive audit of the published tables, without distributing source tables."""
import json
from pathlib import Path
import csv

root = Path(__file__).resolve().parents[1]
folder = root / "target/standards"
with (folder / "checks.csv").open("r", encoding="utf-8-sig", newline="") as stream:
    cells = list(csv.reader(stream, delimiter=";"))[1:]
sources = {}
for path in (root / "data/rolled").glob("*/*/catalog.json"):
    meta = json.loads(path.read_text(encoding="utf-8"))
    sources[meta["id"]] = [meta["standard"] + " · " + meta["title"], meta["source_table"]]
rows = [[k, name, key, float(ref), float(value), float(delta)] for k, name, key, ref, value, delta in cells]
page = """<!doctype html><html lang="ru"><meta charset="UTF-8">
<title>RConcrete Sections · Сверка сортаментов</title>
<meta name="viewport" content="width=device-width, initial-scale=1">
<style>
*{box-sizing:border-box}body{margin:0 auto;padding:24px;max-width:1410px;color:#152f45;background:#f4f7f9;font:15px/1.5 system-ui,sans-serif}
header{display:flex;align-items:center;justify-content:space-between;color:#006e64;font-weight:650}
h1{font-size:clamp(23px,3vw,34px);margin:18px 0 6px}p{margin:8px 0;max-width:1040px}
nav{display:flex;gap:12px;flex-wrap:wrap;margin:20px 0 10px}input,select,button{font:inherit;padding:8px;background:white;border:1px solid #bdceda;border-radius:6px;max-width:100%}button{cursor:pointer}
#src{max-width:min(100%,510px)}#list{border:1px solid #d5e0e5;border-radius:10px;overflow:auto;max-height:58vh;background:white}
table{width:100%;border-spacing:0;font-variant-numeric:tabular-nums}th{position:sticky;top:0;background:#163949;color:white}
th,td{text-align:right;white-space:nowrap;padding:9px 14px;border-bottom:1px solid #e1eaef}td:first-child,th:first-child,td:nth-child(2),th:nth-child(2){text-align:left}
tbody tr:hover{background:#e2f5ef}td.warn{background:#fff1dd;color:#9e4b10}td.bad{background:#ffdfdc;color:#98332f}
a{color:#006e64}footer{display:flex;align-items:center;gap:14px;margin:12px 0}#n{margin-right:auto}details{margin-top:20px}summary{cursor:pointer;color:#006e64}
</style>
<header><span>RConcrete Sections</span><span>01 / Сверка таблиц</span></header>
<h1>Расчёт по контуру и табличные значения</h1>
<p>4 085 профилей · 11 сортаментов · 16 483 числовых пар. Сопоставлена исходная форма. Для каждой строки доступен источник. В четырёх ячейках с нарушенной записью чисел уточнены разделители по копиям таблиц.</p>
<p>Расхождение равно (расчёт / таблица − 1) × 100 %. Пороги служат для отбора строк. Они не означают нормативный допуск. Сохранены и подозрительные значения электронных публикаций.</p>
<nav><select id="src" aria-label="Сортамент"><option value="">Все сортаменты</option></select>
<input type="search" id="search" placeholder="Поиск профиля" aria-label="Поиск профиля">
<select id="field" aria-label="Характеристика"><option value="">Все показатели</option></select>
<select id="err" aria-label="Порог"><option value="1">Отклонение больше 1 %</option><option value="5">Больше 5 %</option><option value="-1">Все строки</option></select></nav>
<div id="list"><table><thead><tr><th>Источник</th><th>Профиль</th><th>Величина</th><th>Таблица</th><th>Расчёт</th><th>Разница, %</th></tr></thead><tbody id="results"></tbody></table></div>
<footer><span id="n"></span><button id="prev">Назад</button><button id="next">Далее</button></footer>
<details open><summary>Как читать таблицу</summary>
<p>Оси приведены к обозначениям документа. В таблице Б.1 ГОСТ 32931 длинная сторона горизонтальна. Для неравнополочных швеллеров главные моменты упорядочены по величине. Масса рассчитана по площади при 7 850 кг/м³. Обозначение Т1 или Т2 соответствует номеру таблицы.</p>
<p>Для шпунта Iwall и Wwall приведены к метру стенки с двумя разнонаправленными профилями и осью на 215 мм ниже верха. Глубина центра тяжести depth задана от верха одиночного шпунта. Для R₄ принято 20 мм.</p>
<p>Например, для 10Б1 в электронной таблице ГОСТ 26020 указано 17,1 см⁴. <a href="https://portal.stroimdom.com.ua/files/docs/gost-26020-83.pdf#page=2">В копии ГОСТ в PDF</a> указано 171 см⁴. В расчёте 171,012 см⁴. Причины остальных расхождений требуют отдельного анализа.</p>
<p>Эти таблицы проверяют геометрию и массу. Проверка кручения и сдвига приведена в отдельном отчёте.</p></details>
<script>
const data=__DATA__, sources=__SOURCE__;
const [src,search,field,err,results,back,forward,count]=['src','search','field','err','results','prev','next','n'].map(k=>document.getElementById(k));
const unit=f=>f==='A'?'см²':f==='m'?'кг/м':f==='depth'?'мм':f==='Iwall'?'см⁴/м':f==='Wwall'?'см³/м':f.startsWith('I')?'см⁴':f.startsWith('W')?'см³':'см';
for(const k of [...new Set(data.map(r=>r[0]))].sort())src.add(new Option(sources[k][0],k));
for(const f of [...new Set(data.map(r=>r[2]))].sort())field.add(new Option(f+' · '+unit(f),f));
const norm=s=>s.toLowerCase().replaceAll(',','.').replace(/[xх*]/g,'×').replaceAll(' ','');
const fmt=x=>x.toLocaleString('ru-RU',{maximumFractionDigits:6});
data.sort((a,b)=>Math.abs(b[5])-Math.abs(a[5]));
let page=0,rows=[];
function show(){
 results.replaceChildren();
 for(const [k,name,f,a,b,d] of rows.slice(page*100,page*100+100)){
  const tr=results.insertRow(), link=document.createElement('a');
  link.href=sources[k][1];link.rel='noopener';link.target='_blank';link.title=sources[k][0];link.textContent=sources[k][0].split(' · ')[0];
  tr.insertCell().append(link);
  for(const s of [name,f+' · '+unit(f),fmt(a),fmt(b),fmt(d)])tr.insertCell().textContent=s;
  tr.lastChild.className=Math.abs(d)>5?'bad':Math.abs(d)>1?'warn':'';
 }
 count.textContent='Строк '+rows.length+' · '+(rows.length?page+1:0)+' из '+Math.ceil(rows.length/100);
 back.disabled=page===0;forward.disabled=(page+1)*100>=rows.length;document.getElementById('list').scrollTop=0;
}
function filter(){
 const q=norm(search.value);
 rows=data.filter(([k,n,f,a,b,d])=>(!src.value||k===src.value)&&(!field.value||f===field.value)&&Math.abs(d)>+err.value&&norm(n).includes(q));
 page=0;show();
}
for(const c of [src,field,err,search])c.oninput=filter;
back.onclick=()=>{page--;show()};forward.onclick=()=>{page++;show()};filter();
</script></html>"""
for key, obj in (("__DATA__", rows), ("__SOURCE__", sources)):
    page = page.replace(key, json.dumps(obj, ensure_ascii=False, separators=(",", ":")).replace("<", "\\u003c"))
(folder / "comparison.html").write_text(page, encoding="utf-8")
