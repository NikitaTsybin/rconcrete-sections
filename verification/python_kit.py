"""Собирает автономный комплект из одного готового wheel и примеров."""
import argparse
from email.parser import BytesParser
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile

ROOT = Path(__file__).resolve().parents[1]


def make_kit(wheel: Path) -> Path:
    with ZipFile(wheel) as package:
        [metadata] = [p for p in package.namelist() if p.endswith(".dist-info/METADATA")]
        fields = BytesParser().parsebytes(package.read(metadata))
    if fields["Name"] != "rconcrete-sections":
        raise ValueError(f"Неизвестный пакет {wheel.name}")
    version = fields["Version"]
    platform = wheel.stem.rsplit("-", 1)[-1]
    archive = wheel.with_name(f"rconcrete-sections-{version}-python-{platform}.zip")
    instructions = f"""RConcrete Sections {version} для Python · {platform}

1. Распакуйте архив. Откройте терминал в папке с файлом .whl.
   Используйте обычный 64-разрядный CPython 3.10 или новее под указанную платформу.
   В Windows вместо python можно использовать py.

2. Установите библиотеку в окружение своего проекта. Интернет и Rust не требуются.

python -m pip install --no-index --only-binary=:all: ./{wheel.name}

3. Запустите пример. Первая строка должна содержать версию {version}.
   Для 30Б1 ожидается A = 40.801 см² и It = 8.5193 см⁴.

python sections.py

4. При желании установите дополнительные пакеты из интернета для рисунка и блокнота.

python -m pip install jupyterlab ipykernel numpy matplotlib pandas
python sections.py --plot assembly.png
python -m jupyterlab sections.ipynb

Выберите в Jupyter то же окружение, в котором установили библиотеку.
Полное описание API https://github.com/NikitaTsybin/rconcrete-sections/blob/main/python/README.md
"""
    with ZipFile(archive, "w", ZIP_DEFLATED) as out:
        out.write(wheel, wheel.name)
        for file in ("examples/sections.py", "examples/sections.ipynb", "LICENSE"):
            out.write(ROOT / file, Path(file).name)
        out.writestr("README.txt", instructions.encode("utf-8-sig"))
    return archive


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directory", type=Path, help="Папка с одним wheel")
    [wheel] = list(parser.parse_args().directory.glob("rconcrete_sections-*.whl"))
    print(make_kit(wheel))
