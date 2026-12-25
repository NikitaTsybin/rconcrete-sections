# Сортамент для построения контуров

Состояние каталога на 24 декабря 2026 года для РФ. В TSV входят обозначение и геометрия. Справочные массы, площади, моменты инерции и механические свойства в эти данные не входят. Марку стали выбирают в проекте отдельно. При добавлении проверяйте соответствие марки, вида продукции и интервала толщин.

| Файл | Стандарт и таблицы | Позиций |
|---|---|---:|
| [ibeam.tsv](ibeam.tsv) | [ГОСТ 35087-2024](https://protect.gost.ru/gost/details/63278470-4edb-4de1-88ca-2da45c12d7d4), [табл. 1](https://meganorm.ru/mega_doc/norm_update_04112024/gost_gosudarstvennyj-standart/0/gost_35087-2024_mezhgosudarstvennyy_standart_dvutavry.html) | 357 |
| [channel.tsv](channel.tsv) | [ГОСТ 8240-97](https://protect.gost.ru/gost/details/83e3d647-9d84-48cd-b105-72378de872a5), [табл. 1–5](https://meganorm.ru/mega_doc/norm/gost_gosudarstvennyj-standart/3/gost_8240-97_shvellery_stalnye_goryachekatanye_sortament_utv.html) | 78 |
| [angle.tsv](angle.tsv) | [ГОСТ 8509-93](https://protect.gost.ru/gost/details/c12253e4-5eaa-4175-a644-9ee4b3c1c948), [табл. 1](https://meganorm.ru/mega_doc/norm/gost_gosudarstvennyj-standart/5/gost_8509-93_ugolki_stalnye_goryachekatanye_ravnopolochnye.html) | 89 |
| [angle_u.tsv](angle_u.tsv) | [ГОСТ 8510-86](https://protect.gost.ru/gost/details/3ada63d9-9b02-4d2e-a73d-dcd47ecff4a4), [сортамент](https://meganorm.ru/Data2/1/4294852/4294852729.htm) | 62 |
| [square.tsv](square.tsv), [box.tsv](box.tsv) | [ГОСТ 30245-2003](https://protect.gost.ru/gost/details/18e29a0a-53b2-4e7f-97bc-f3433e46896d), [табл. 1, 2](https://meganorm.ru/mega_doc/norm/gost_gosudarstvennyj-standart/4/gost_30245-2003_mezhgosudarstvennyy_standart_profili_stalnye.html) | 155 и 422 |
| [round.tsv](round.tsv) | [ГОСТ 10704-91](https://protect.gost.ru/gost/details/9d92e82e-d057-436a-abd4-5a56a7e07e96), [табл. 1 в редакции изменения № 3](https://e-ecolog.ru/docs/LbQ04YVsmr1lGjvn4NtjC), электросварные прямошовные | 1 293 |

Дата введения [ГОСТ 8240-2026](https://protect.gost.ru/gost/details/3434a317-0a9a-44d3-8300-e8e2f634f285) и [ГОСТ 8509-2026](https://protect.gost.ru/gost/details/ad952c30-b4b4-4ec0-8947-c8aea3b9a062) — 1 апреля 2027 года. Новые редакции в эти файлы не подмешаны.

## Как читать размеры

Величины в мм, уклон в процентах. Для двутавров и швеллеров h и b задают габарит, s — стенку, t — толщину полки посередине свеса. R обозначает скругление у стенки, r — у носка полки. Швеллер обращён полками вправо. Для швеллеров У в столбце i_pct стоит 0 как признак отсутствия единственного номинального уклона. При построении принято 8 % с возможностью изменения в диапазоне 4–10 % по п. 2.4.1. Для С используется уклон из таблицы 5, прочерк соответствует параллельным граням. Для двутавров У принято 8,7 % по примечанию 5 к таблице 1, носки полок без скругления по рисунку 2.

У уголков вертикальная полка h, горизонтальная b. У труб h и b — наружные размеры, у круглых оба равны D. Уголки и трубы используют одну толщину t. У квадратных и прямоугольных труб наружный R принят равным 2t при t ≤ 6 мм, 2,5t при 6 < t ≤ 10 мм и 3t при t > 10 мм, внутренний радиус равен R − t. При ручной правке R управляется отдельно.

Контур строится по номинальным размерам. Значения радиусов и уклонов для построения не описывают производственные отклонения. Справочные площади не подгоняются. Например, у 14Л по указанным в таблице 4 размерам получается около 7,92 см² при справочном значении 7,57 см². Для 25ДК7 свес построен из b и s, без использования справочного bw.

[Примеры построения из данных каталога](examples.svg)
