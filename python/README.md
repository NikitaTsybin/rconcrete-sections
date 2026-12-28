# RConcrete Sections для Python

Интерфейс использует расчётное ядро Rust через PyO3. Размеры задаются в мм, точки в порядке (y, z). NumPy и pandas нужны только для преобразования массивов, таблиц и примеров.

## Быстрый старт на Python без установки Rust

[Скачать ZIP с примерами для Windows x64](https://github.com/NikitaTsybin/rconcrete-sections/releases/download/v0.1.3/rconcrete-sections-0.1.3-python-win_amd64.zip) · [Скачать только wheel](https://github.com/NikitaTsybin/rconcrete-sections/releases/download/v0.1.3/rconcrete_sections-0.1.3-cp310-abi3-win_amd64.whl) · [Все файлы выпуска](https://github.com/NikitaTsybin/rconcrete-sections/releases/tag/v0.1.3)

Нужен обычный 64-разрядный CPython 3.10+ с GIL. Для **Windows x64** установите библиотеку одной командой

```shell
python -m pip install --only-binary=:all: https://github.com/NikitaTsybin/rconcrete-sections/releases/download/v0.1.3/rconcrete_sections-0.1.3-cp310-abi3-win_amd64.whl
```

**Установка без интернета**. Скачайте ZIP и распакуйте его. В папке с файлом `.whl` выполните

```shell
python -m pip install --no-index --only-binary=:all: ./rconcrete_sections-0.1.3-cp310-abi3-win_amd64.whl
python sections.py
```

Если скачали только wheel, выполните первую команду и проверьте установку примером ниже. Скрипт `sections.py` и блокнот `sections.ipynb` входят в ZIP. В Windows вместо `python` можно использовать `py`. Для другой платформы выберите соответствующий wheel среди файлов выпуска. Расчётное ядро Rust и каталог входят в пакет.

```python
import rconcrete_sections as rs

beam = rs.profile("ibeam", "30Б1")
print(round(beam.properties().A / 100, 3))          # 40.801 см²
saved = beam.precomputed(nu=0.3)
if saved is not None:
    print(round(saved.It / 10_000, 4))             # 8.5193 см⁴
```

Для запуска [блокнота](../examples/sections.ipynb) из распакованного комплекта установите дополнительные зависимости в том же окружении

```shell
python -m pip install jupyterlab ipykernel numpy matplotlib pandas
python -m jupyterlab sections.ipynb
```

[Скрипт](../examples/sections.py) работает и отдельно от исходного дерева. Команда `python sections.py --plot assembly.png` создаёт рисунок с центрами тяжести и сдвига, если установлен Matplotlib.

## Локальная установка из исходников

Понадобятся Python 3.10 или новее, Rust и системный компоновщик. Из корня библиотеки в выбранном виртуальном окружении выполните

```shell
python -m pip install ".[notebook]"
python -m jupyterlab examples/sections.ipynb
```

Для установки без блокнота достаточно `python -m pip install .`. При изменении Rust-кода расширение нужно собрать заново. Исходники примера находятся в [sections.ipynb](../examples/sections.ipynb).

<img src="../examples/assembly.png" width="430" alt="Два двутавра 30Б1 с парой уголков и положением центров тяжести и сдвига">

## Чертёж из текста RCS

В [блокноте Jupyter](../examples/sections.ipynb) раздел 9 строит уголок по коду RCS. Раздел 10 показывает два спаренных двутавра, два уголка и сборку из четырёх профилей. Для чтения шаблона из файла выполните из корня библиотеки

```python
from pathlib import Path
import rconcrete_sections as rs

code = Path("data/rolled/angle_equal/geometry.rcs").read_text(encoding="utf-8-sig")
drawing = rs.rcs(code, dict(b=100, h=100, t=8, R=12, r=4), angle_step=2.5)
print(drawing.properties.A, drawing.properties.Iy)
outer, holes = drawing.contour.arrays()
```

Метод принимает текст и словарь размеров по именам из `\parameters`. Свойства вычисляются по исходной геометрии, `angle_step` задаёт шаг дуг для ломаной. Параметр `center` задаёт положение точки вставки, `angle` — угол поворота в градусах. При `\centroid{auto}` точка вставки совпадает с центром тяжести. Без команды `\centroid` это начало координат чертежа. Для шаблона с упрощённой формой доступно `simplified=True`. Для совместного расчёта передайте контуры с общей гранью в `rs.shear_parts()`.

**Точность дуг.** `drawing.properties` учитывает исходные кривые. При вызове `rs.shear_parts([drawing.contour])` или `rs.torsion(drawing.contour.outer, drawing.contour.holes)` решатель получает ломаную и не восстанавливает дуги. Увеличение `elements` уточняет только сетку внутри этой ломаной. Для проверки сходимости отдельно уменьшайте `angle_step` при построении контура и увеличивайте `elements` при расчёте.

## Выбор редакции и формы

```python
import rconcrete_sections as rs

beam = rs.profile("ibeam", "30Б1", standard="gost-26020-83")
channels = rs.catalog("channel_bent", subclass="2")
channel = rs.profile("channel_bent_unequal", "43×106×32×3 · Т2")
pile = rs.profile("sheet_pile", "Л5-УМ")
print(channel.dimensions["b1"], pile.dimensions["pitch"], pile.properties().A)
```

Вызов без `standard` выбирает основной сортамент семейства. Все варианты перечислены в `rs.catalogs()`. Гнутые уголки доступны как `angle_bent_equal` и `angle_bent_unequal`. Все 19 сортаментов содержат готовые результаты. Для Л4 и Л5 укажите документ, например `p = rs.profile("sheet_pile", "Л4", standard="tu-u-27-1-26524137-1375-2008")`. Основной документ семейства содержит Л5-УМ. Свойство `p.calculation_status` показывает состояние набора (`current`, `missing`, `stale`). Для недоступной формы или изменённых размеров `precomputed()` возвращает `None`.

## Готовые значения из просмотрщика

```python
import rconcrete_sections as rs

p = rs.profile("ibeam", "30Б1")
v = p.precomputed()
if v is not None:
    print(v.It, v.Iomega, v.kappa_y, v.kappa_z)
    print(v.Asy, v.Asz, v.ys, v.zs, v.compliance)

simple = p.precomputed(simplified=True)
table = rs.catalog("channel").to_dataframe(include_precomputed=True)
print(table[["name", "It", "Iomega", "kappa_y", "kappa_z"]])
```

`p.precomputed(nu=0.3)` возвращает сохранённые характеристики для локальных осей. У результата `p.precomputed(nu=0.3)` поля `ys, zs` и `yt, zt` задают соответственно S и T в мм от центра габарита. Для смещений как в просмотрщике вычтите `yc, zc` из `p.properties()` для той же формы. Прямой вызов `p.shear()` выдаёт `torsion.trefftz_offset` от центра тяжести сетки, а `p.torsion()` выдаёт такое же смещение в `fine.trefftz_offset`.

Основная сетка каталога и расчёт по умолчанию в Python ориентированы на 5 000 КЭ (`rs.CATALOG_ELEMENTS`), грубая сетка на 1 250 КЭ. По умолчанию ν = 0. Доступны шесть значений `rs.CATALOG_NU` от 0 до 0,5 с шагом 0,1. Таблицу можно получить через `rs.catalog("ibeam").to_dataframe(include_precomputed=True, nu=0.3)`. Поля `elements` и `target` показывают фактическое и целевое число КЭ. Изменения при сгущении сетки выражены в долях. Для аналитического It поле `change_It` пустое. При отсутствии данных для заданных размеров и формы весь результат равен `None`. Для ν вне списка, поворота или иной сетки явно вызовите `shear()`. Методы чтения не запускают МКЭ.

## Выбор сечения

```python
import rconcrete_sections as rs

print(rs.templates())  # Названия и размеры стандартных и параметрических форм
print(rs.families())   # Семейства сортамента, ГОСТ и число строк
beams = rs.catalog("ibeam")
print(rs.subclasses("ibeam"))  # Код, название и число типоразмеров
wide = rs.catalog("ibeam", subclass="Ш")
special = rs.catalog("channel", subclass="С")
print(special[0].subclass)  # С
p = rs.profile("ibeam", "30Б1")
print(p.name, p.standard, dict(p.dimensions))
g = p.properties()
print(g.A, g.Iy, g.Iz, g.Wy, g.Wz)
print(p.rectangles())
outer, holes = p.contour(angle_step=10).arrays()   # NumPy
df = beams.to_dataframe(include_properties=True)  # pandas
```

По умолчанию таблица содержит только обозначения, стандарт и размеры. Список семейств установленной сборки возвращает `rs.families()`.

| Код | Семейство |
| --- | --- |
| `ibeam` | Двутавр |
| `channel` | Швеллер |
| `angle` | Уголок равнополочный |
| `angle_u` | Уголок неравнополочный |
| `square` | Труба квадратная |
| `box` | Труба прямоугольная |
| `round` | Труба круглая |
| `channel_bent` | Швеллер гнутый равнополочный |
| `channel_bent_unequal` | Швеллер гнутый неравнополочный |
| `angle_bent_equal` | Уголок гнутый равнополочный |
| `angle_bent_unequal` | Уголок гнутый неравнополочный |
| `sheet_pile` | Шпунт Ларсена |

| Функция | Тип | Обязательные размеры | Дополнительные размеры |
|---|---|---|---|
| standard | circle | d | |
| standard | annulus | d, t | |
| standard | rectangle, ellipse, triangle | b, h | |
| parametric | ibeam, channel | b, h, s, t | R, r, i_pct |
| parametric | tee | b, h, s, t | R, r |
| parametric | angle | b, h, t | R, r |
| parametric | box | b, h, t | R |

Габариты b и h измеряются вдоль y и z. Эллипс задаётся полными диаметрами. У равнобедренного треугольника вершина сверху. Для кольца d означает наружный диаметр. s задаёт толщину стенки, t — толщину полки посередине свеса или толщину трубы и уголка. R задаёт радиус у стенки, r — у конца полки, i_pct — уклон в процентах. Для коробки R задаёт наружный радиус, равный нулю для острых углов. Для скруглённых углов R ≥ t, внутри принят радиус R − t. Все необязательные величины по умолчанию нулевые.

```python
rect = rs.standard("rectangle", b=100, h=160)
tee = rs.parametric("tee", b=140, h=180, s=8, t=12, R=10)
g = tee.properties(center=(400, 200), angle=30)
print(g.yc, g.zc, g.Wy_minus, g.Wy_plus)
print(rect.torsion().It)
t = tee.torsion(elements=2400)
print(t.It, t.Iomega, t.change_It, t.change_Iomega)
```

В `properties()` и `contour()` положение задаётся центром габарита и углом поворота в градусах от +y к +z. Wy и Wz возвращают меньший из двух моментов сопротивления по соответствующей оси. Суффиксы minus и plus указывают на минимальную и максимальную координаты края сечения. Все поля доступны через `g.as_dict()`.

Для построения ломаной используйте `p.contour().outer` и `.holes`. Шаг дуги от 0,01 до 90°. Для упрощённой формы укажите `simplified=True` в properties, contour или torsion. У прокатной круглой трубы есть только исходная форма. Метод rectangles возвращает пары противоположных углов блоков в локальных координатах.

## Пользовательский контур

```python
outer = [[0, 0], [100, 0], [100, 160], [0, 160]]
hole = [[20, 45], [60, 45], [60, 125], [20, 125]]
g = rs.properties(outer, holes=[hole])
t = rs.torsion(outer, holes=[hole])
```

Можно передать списки и двумерные массивы. Кольца замыкаются автоматически. У открытого профиля без отверстий для расчёта Iω по ломаной укажите `open_profile=True`. Для встроенных типов признак выбирается автоматически. [Метод расчёта и ограничения](../TORSION.md).

Для проверки установленного пакета в окружении разработчика предусмотрены команды

```shell
python -m pip install ".[test]"
python -m pytest
```

## Поперечный сдвиг

```python
import rconcrete_sections as rs

p = rs.profile("ibeam", "30Б1")
s = p.shear(nu=0, elements=2400)
print(s.kappa_y, s.kappa_z, s.Asy, s.Asz)
print(s.Cyz, s.compliance, s.ys, s.zs)
print(s.torsion.It, s.torsion.Iomega)

pair = rs.shear_parts([p.contour(2.5, center=(y,0)) for y in (-74.5, 74.5)])
print(pair.kappa_y, pair.kappa_z, pair.parts)
```

Вызов `rs.shear(outer, holes=...)` работает с координатами произвольного контура. Метод `p.shear()` также принимает center, angle и simplified. Все координаты центра сдвига заданы в системе расчёта. Смещение относительно центра тяжести равно (s.ys − s.yc, s.zs − s.zc). В `rs.shear_parts` передаются контуры с общей гранью. Шаг ломаной задаётся при создании каждого контура. Учитывается полная совместная работа частей без проскальзывания. Для всех частей используется один материал. По умолчанию ν = 0. [Формулы и единицы](../SHEAR.md).

### Выбор редакции сортамента

```python
import rconcrete_sections as rs

for c in rs.catalogs("ibeam"):
    print(c.id, c.standard_id, c.standard, c.table, c.source, c.count)
p = rs.profile(family="ibeam", standard="gost-35087-2024", name="30Б1")
print(p.catalog_id, p.standard, p.subclass)
print(rs.subclasses("ibeam", standard="ГОСТ 35087-2024"))
cid = "gost-35087-2024-beam"
p = rs.profile("ibeam", "30Б1", catalog_id=cid)
wide = rs.catalog("ibeam", subclass="Ш", catalog_id=cid)
```

Параметр `standard` принимает ID редакции или полное обозначение документа. Вместо него можно передать `catalog_id`. Без обоих параметров сохраняется выбор основного сортамента семейства. Передача идентификатора другого семейства вызывает `ValueError`.
