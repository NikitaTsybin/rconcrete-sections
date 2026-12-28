# Проверка дополнительных сортаментов

[Реестр ГОСТов](gost_register.html) · [Разбор и воспроизведение](gost_register.md) · [Сводка и результаты](standards.md) · [Независимый расчёт](additional_mechanics.csv)

Из корня проекта после сборки текущей библиотеки и обновления `viewer.html` выполните в окружении Python с установленными `sectionproperties==3.7.3`, `beautifulsoup4` и `lxml`

```shell
python verification/check_additional_cache.py
python verification/additional_mechanics.py
python verification/check_standards.py
python verification/standards_view.py
```

Первая команда проверяет сохранённые результаты 11 сортаментов. Вторая повторяет независимый расчёт на 11 профилях. В CSV префиксные обозначения It и Iomega относятся к мм⁴ и мм⁶ соответственно. Суффикс `_ref` означает sectionproperties, `_pct` — 100 × (результат библиотеки / результат sectionproperties − 1). Для Iomega сопоставимы строки при ν = 0.

Для третьей команды сохраните локальные копии HTML в UTF-8 по адресам `source_table` из паспортов сортаментов. Имена в папке `target` должны быть `26020.htm`, `sto.htm`, `8278.htm`, `8281.htm`, `19771.htm`, `19772.htm`, `32931.htm`, `8732.htm`. Другую папку можно передать первым аргументом. Для шпунта пять значений из карточки ЕВРАЗа указаны прямо в скрипте. Если изменится структура HTML или редакция таблиц, необходимо проверить индексы и сопоставление колонок.

Результаты двух последних команд доступны локально в `target/standards/checks.csv` и `target/standards/comparison.html`. Исходные публикации и их полные таблицы в репозиторий не включаются.

# Сверка характеристик кручения

Откройте [отчёт](torsion.html). Данные взяты из [справочных строк](reference.tsv), [сопоставления с sectionproperties](comparison.csv) и [проверки по OpenCS](opencs.csv). Все результаты приведены для исходной формы. В CSV разделитель полей — точка с запятой, десятичный знак — точка. Для отсутствующего Iω оставлено пустое поле. Источники и оговорки приведены в отчёте. Снимок на 25.12.2026.

Для повторения проверки из корня проекта в отдельном окружении с установленной сборкой Python используйте

```shell
python -m pip install sectionproperties==3.7.3
python verification/compare.py
python verification/opencs.py
python verification/report.py
```

Рабочий пример проверен в Windows на Python 3.10.4. Пакет sectionproperties нужен только для независимой проверки. Формирование отчёта читает сохранённые результаты и не требует установки сторонних зависимостей.

В comparison.csv поля It, Iw относятся к расчёту с целевыми 9600 КЭ, суффикс base — к расчёту с целевыми 2400 КЭ. Оба вызова используют шаг 2,5° на своей мелкой сетке. Префикс ref означает sectionproperties, table — справочную строку. Колонки с pct содержат отклонения в процентах. Для круглой трубы аналитика не зависит от заданного числа КЭ. Нулевое изменение исключено из статистики сгущения сетки.

Ссылки на таблицы Dlubal могут перенаправлять в общий каталог. Контрольные строки зафиксированы в reference.tsv вместе с размерами. Профили UPE задаются размерами карточек Staticstools, без добавления в сортамент. Проверка не подразумевает эквивалентности стандартов или моделей депланации.

## Сдвиг

[Отчёт](shear.html) · [Сопоставление](shear.csv) · [Независимый расчёт](shear_reference.csv)

Для версии 0.1.1 использована та же выборка из comparison.csv. Добавлены цельный прямоугольник, три разбиения, две пары двутавров и четыре проверки при ν = 0,3. В окружении с установленной библиотекой и sectionproperties 3.7.3 запустите из корня проекта

```shell
python verification/shear_reference.py
python verification/shear_compare.py
python verification/shear_report.py
```

В независимом расчёте части объединяются средствами Shapely. В RConcrete шов сохраняется для интегрирования по частям. Для контроля при ν = 0,3 в sectionproperties задан один материал с E = 1. В файле shear.csv все размеры в мм, площади в мм², It в мм⁴. Поля ref относятся к sectionproperties, base к RConcrete с целевыми 2400 КЭ. Основные величины относятся к 9600 КЭ. В таблицах показано фактическое количество элементов.

## Повторный аудит и предельные геометрии

[Сравнение до и после](limits.html) · [Исходный отчёт](before/limits.html) · [Основной расчёт](limits.csv) · [Прямой метод](limits_direct.csv) · [Сравнение с sectionproperties](limits_reference.csv)

Для воспроизведения нужны текущая сборка Python с обычным итерационным методом и sectionproperties 3.7.3. Команда для прямого решателя ниже приведена для PowerShell. Прогон обновляет CSV и отчёт. В папке `before` остаются результаты исходного решателя 0.1.2. В `limits_curves.csv` эллипс передаётся как кривая, в `limits.csv` он задаётся многоугольником.

```powershell
maturin develop --release
python verification/limits.py
cargo run --release --quiet --features catalog-direct --example limits_direct | Set-Content -Encoding utf8 verification/limits_direct.csv
cargo run --release --quiet --features torsion --example limits_curves | Set-Content -Encoding utf8 verification/limits_curves.csv
python verification/limits_reference.py
python verification/limits_tips.py
python verification/limits_report.py
```

В CSV поле `parameter` задаёт толщину стенки в мм для кольца, коробки и уголка, относительное отличие полуосей для эллипса, длину контакта в мм для составного сечения либо угол в градусах для проверки поворота. Число элементов на итоговой сетке указано в `elements`. Знак разности в процентах соответствует 100 × (результат / ориентир − 1). Для матрицы использована относительная норма Фробениуса. Поле `part_error` показывает абсолютную невязку суммирования вкладов частей в компоненты матрицы, в мм⁻². Время решения не сравнивается.

Постоянные проверки S-04 находятся в [tests/audit.rs](../tests/audit.rs). Поворот и сдвиг уголка проверяет [tests/shear.rs](../tests/shear.rs) при включённом признаке `torsion`. Исследовательские серии запускаются отдельно от модульных тестов и не меняют базу характеристик.
