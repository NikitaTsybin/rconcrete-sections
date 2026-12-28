"""Сечения RConcrete. Размеры в мм, координаты (y, z), углы в градусах."""
from __future__ import annotations

from collections.abc import Iterable, Mapping, Sequence
from dataclasses import asdict, dataclass, field
from types import MappingProxyType
from typing import overload

from . import _core

__version__ = _core.__version__
CATALOG_ELEMENTS = _core.CATALOG_ELEMENTS
CATALOG_NU = tuple(_core.CATALOG_NU)
Point = tuple[float, float]
Ring = tuple[Point, ...]
Coordinates = Iterable[Iterable[float]]


@dataclass(frozen=True, slots=True)
class Family:
    key: str
    label: str
    standard: str
    count: int


@dataclass(frozen=True, slots=True)
class CatalogInfo:
    id: str
    family: str
    standard: str
    count: int
    standard_id: str
    revision: int | None
    table: str
    source: str
    source_table: str
    primary: bool


@dataclass(frozen=True, slots=True)
class Subclass:
    code: str
    label: str
    count: int


@dataclass(frozen=True, slots=True)
class Properties:
    """Центральные моменты в мм⁴, моменты сопротивления в мм³."""
    A: float
    yc: float
    zc: float
    Sy: float
    Sz: float
    Iy: float
    Iz: float
    Iyz: float
    I1: float
    I2: float
    angle_deg: float | None
    iy: float
    iz: float
    Wy_minus: float
    Wy_plus: float
    Wz_minus: float
    Wz_plus: float
    y_min: float
    y_max: float
    z_min: float
    z_max: float

    @property
    def Wy(self) -> float:
        return min(self.Wy_minus, self.Wy_plus)

    @property
    def Wz(self) -> float:
        return min(self.Wz_minus, self.Wz_plus)

    def as_dict(self) -> dict[str, float | None]:
        return dict(asdict(self), Wy=self.Wy, Wz=self.Wz)


@dataclass(frozen=True, slots=True)
class Sample:
    It: float
    Iomega: float | None
    elements: int
    iterations: int
    residual: float
    area_difference: float
    trefftz_offset: Point


def _change(a: float | None, b: float | None) -> float | None:
    return None if a is None or b is None or b == 0 else abs(a - b) / abs(b)


@dataclass(frozen=True, slots=True)
class Torsion:
    """It в мм⁴, Iomega в мм⁶. Изменения по сеткам выражены в долях."""
    method: str
    fine: Sample
    coarse: Sample | None

    @property
    def It(self) -> float:
        return self.fine.It

    @property
    def Iomega(self) -> float | None:
        return self.fine.Iomega

    @property
    def change_It(self) -> float | None:
        return _change(self.coarse.It, self.It) if self.coarse else None

    @property
    def change_Iomega(self) -> float | None:
        return _change(self.coarse.Iomega, self.Iomega) if self.coarse else None


def _torsion(data) -> Torsion:
    method, fine, coarse = data
    return Torsion(method, Sample(*fine), Sample(*coarse) if coarse else None)


@dataclass(frozen=True, slots=True)
class ShearPart:
    """Вклад части в податливость при нагружении всего сечения."""
    A: float
    elements: int
    Cyy: float
    Czz: float
    Cyz: float


@dataclass(frozen=True, slots=True)
class ShearSample:
    """Сдвиг по y, z. Площади в мм², координаты в мм, C без 1/G в мм⁻²."""
    A: float
    kappa_y: float
    kappa_z: float
    Asy: float
    Asz: float
    Cyy: float
    Czz: float
    Cyz: float
    ys: float
    zs: float
    yc: float
    zc: float
    iterations: tuple[int, int]
    residuals: Point
    torsion: Sample
    parts: tuple[ShearPart, ...]

    @property
    def elements(self) -> int:
        return self.torsion.elements

    @property
    def compliance(self) -> tuple[Point, Point]:
        return ((self.Cyy, self.Cyz), (self.Cyz, self.Czz))


@dataclass(frozen=True, slots=True)
class Shear(ShearSample):
    nu: float
    coarse: ShearSample


def _shear(data, nu: float) -> Shear:
    def unpack(row):
        area, k, areas, c, sc, center, it, residuals, torsion, parts = row
        return (area, *k, *areas, *c, *sc, *center, it, residuals, Sample(*torsion),
                tuple(ShearPart(a, n, *v) for a, n, v in parts))
    fine, coarse = data
    return Shear(*unpack(fine), nu, ShearSample(*unpack(coarse)))


@dataclass(frozen=True, slots=True)
class Contour:
    """Замкнутые ломаные. Последняя точка повторяет первую."""
    outer: Ring
    holes: tuple[Ring, ...]

    def arrays(self):
        """Внешний контур и кортеж отверстий в виде массивов NumPy (n, 2)."""
        import numpy as np
        return np.asarray(self.outer), tuple(np.asarray(h) for h in self.holes)


@dataclass(frozen=True, slots=True)
class Drawing:
    """Свойства исходного контура и его ломаная для графики и обмена."""
    properties: Properties
    contour: Contour


def rcs(source: str, dimensions: Mapping[str, float], *, center: Point = (0, 0),
        angle: float = 0, angle_step: float = 10, simplified: bool = False) -> Drawing:
    """Выполнить текст RCS. center — точка вставки, angle и angle_step в градусах."""
    props, (outer, *holes) = _core.rcs(source, dict(dimensions), _point(center),
                                      angle, simplified, angle_step)
    return Drawing(Properties(**props), Contour(tuple(outer), tuple(tuple(h) for h in holes)))


def _point(pair: Iterable[float]) -> Point:
    y, z = pair
    return float(y), float(z)


def _ring(points: Coordinates) -> list[Point]:
    return [_point(p) for p in points]


@dataclass(frozen=True, slots=True)
class Precomputed:
    """Сохранённые характеристики для локальных осей. Размеры в мм."""
    It: float
    Iomega: float | None
    kappa_y: float
    kappa_z: float
    Asy: float
    Asz: float
    Cyy: float
    Czz: float
    Cyz: float
    ys: float
    zs: float
    elements: int
    analytical_It: bool
    change_It: float | None
    change_Iomega: float | None
    change_kappa_y: float
    change_kappa_z: float
    nu: float
    target: int
    yt: float
    zt: float

    @property
    def compliance(self) -> tuple[Point, Point]:
        return ((self.Cyy, self.Cyz), (self.Cyz, self.Czz))

    def as_dict(self) -> dict:
        return asdict(self)


@dataclass(frozen=True, slots=True)
class Profile:
    source: str
    family: str
    name: str
    standard: str | None
    dimensions: Mapping[str, float]
    _handle: _core.Handle = field(repr=False, compare=False)

    @property
    def catalog_id(self) -> str | None:
        return self._handle.catalog_id()

    @property
    def subclass(self) -> str | None:
        """Код серии сортамента, если она предусмотрена."""
        return self._handle.subclass()

    @property
    def calculation_status(self) -> str:
        """Совместимость паспорта набора с ядром. current, stale или missing."""
        return self._handle.calculation_status()

    def precomputed(self, *, simplified: bool = False, nu: float = 0.0) -> Precomputed | None:
        """Характеристики из каталога или None. Пересчёт не запускается."""
        data = self._handle.precomputed(simplified, nu)
        if data is None:
            return None
        it, iw, k, areas, c, sc, n, analytic, changes, nu, target, tc = data
        return Precomputed(it, iw, *k, *areas, *c, *sc, n, analytic, *changes, nu, target, *tc)

    def properties(self, *, center: Point = (0, 0), angle: float = 0,
                   simplified: bool = False) -> Properties:
        """Характеристики исходных кривых. center задаёт центр габарита."""
        return Properties(**self._handle.properties(_point(center), angle, simplified))

    def contour(self, angle_step: float = 10, *, center: Point = (0, 0),
                angle: float = 0, simplified: bool = False) -> Contour:
        """Точки контура для обмена и графики. Шаг дуги в градусах."""
        outer, *holes = self._handle.rings(_point(center), angle, simplified, angle_step)
        return Contour(tuple(outer), tuple(tuple(h) for h in holes))

    def rectangles(self) -> tuple[tuple[Point, Point], ...]:
        """Пары углов упрощённых блоков в локальных осях или пустой кортеж."""
        return tuple(self._handle.rectangles())

    def shear(self, *, nu: float = 0.0, elements: int = CATALOG_ELEMENTS, simplified: bool = False,
              center: Point = (0, 0), angle: float = 0) -> Shear:
        """Сдвиг и кручение на общей сетке. Центр сдвига в заданных осях."""
        return _shear(self._handle.shear(_point(center), angle, simplified, elements, nu), nu)

    def torsion(self, *, elements: int = CATALOG_ELEMENTS, simplified: bool = False) -> Torsion:
        """Отдельный расчёт кручения. elements задаёт ориентир мелкой сетки."""
        return _torsion(self._handle.torsion(simplified, elements))


@dataclass(frozen=True, slots=True)
class Catalog(Sequence[Profile]):
    family: str
    _rows: tuple[Profile, ...] = field(repr=False)

    def __len__(self) -> int:
        return len(self._rows)

    @overload
    def __getitem__(self, index: int) -> Profile: ...
    @overload
    def __getitem__(self, index: slice) -> Catalog: ...
    def __getitem__(self, index: int | slice) -> Profile | Catalog:
        if isinstance(index, slice):
            return Catalog(self.family, self._rows[index])
        return self._rows[index]

    def to_dataframe(self, *, include_properties: bool = False,
                     include_precomputed: bool = False, simplified: bool = False, nu: float = 0.0):
        """Таблица pandas с размерами и при необходимости характеристиками."""
        import pandas as pd
        rows = []
        for p in self:
            row = {"family": p.family, "name": p.name, "standard": p.standard, "catalog_id": p.catalog_id, "subclass": p.subclass,
                   **p.dimensions}
            if include_properties:
                row.update(p.properties(simplified=simplified).as_dict())
            if include_precomputed:
                saved = p.precomputed(simplified=simplified, nu=nu)
                row.update(saved.as_dict() if saved is not None
                           else dict.fromkeys(Precomputed.__annotations__))
            rows.append(row)
        return pd.DataFrame.from_records(rows)


def families() -> tuple[Family, ...]:
    return tuple(Family(*row) for row in _core.families())


def _rolled(family: str, handle: _core.Handle) -> Profile:
    name, standard_name, dimensions = handle.metadata()
    return Profile("rolled", family, name, standard_name, MappingProxyType(dimensions), handle)


def catalogs(family: str | None = None) -> tuple[CatalogInfo, ...]:
    """Доступные редакции, их источники и таблицы сортаментов."""
    return tuple(CatalogInfo(*row) for row in _core.catalogs()
                 if family is None or row[1] == family)


def _select(family: str, standard: str | None, catalog_id: str | None) -> str | None:
    if standard is None:
        return catalog_id
    if catalog_id is not None:
        raise ValueError("Укажите один из параметров standard или catalog_id")
    return _core.standard_catalog(family, standard)


def subclasses(family: str, *, standard: str | None = None,
               catalog_id: str | None = None) -> tuple[Subclass, ...]:
    """Подклассы выбранной редакции."""
    selected = _select(family, standard, catalog_id)
    return tuple(Subclass(*row) for row in _core.subclasses(family, selected))


def catalog(family: str, *, standard: str | None = None, subclass: str | None = None,
            catalog_id: str | None = None) -> Catalog:
    """Все профили редакции или только указанная серия, например subclass="Ш"."""
    selected = _select(family, standard, catalog_id)
    return Catalog(family, tuple(_rolled(family, p) for p in _core.catalog(family, subclass, selected)))


def profile(family: str, name: str, *, standard: str | None = None,
            catalog_id: str | None = None) -> Profile:
    """Поиск по семейству, редакции и обозначению профиля."""
    return _rolled(family, _core.profile(family, name, _select(family, standard, catalog_id)))


@dataclass(frozen=True, slots=True)
class Template:
    source: str
    key: str
    label: str
    required: tuple[str, ...]
    optional: tuple[str, ...]


def templates() -> tuple[Template, ...]:
    return tuple(Template(source, key, label, tuple(req), tuple(opt))
                 for source, key, label, req, opt in _core.templates())


def _create(source: str, kind: str, dimensions: dict[str, float]) -> Profile:
    spec = next((t for t in templates() if t.key == kind and t.source == source), None)
    if spec is None:
        raise ValueError(f"Нет шаблона {kind} в группе {source}")
    dims = dict.fromkeys(spec.optional, 0.0)
    dims.update({k: float(v) for k, v in dimensions.items()})
    handle = _core.create(kind, dims)
    return Profile(source, kind, kind, None, MappingProxyType(dims), handle)


def standard(kind: str, **dimensions: float) -> Profile:
    """circle(d), annulus(d,t), rectangle(b,h), ellipse(b,h), triangle(b,h)."""
    return _create("standard", kind, dimensions)


def parametric(kind: str, **dimensions: float) -> Profile:
    """ibeam, channel, tee, angle, box. Радиусы и уклон по умолчанию нулевые."""
    return _create("parametric", kind, dimensions)


def properties(outer: Coordinates, holes: Iterable[Coordinates] = ()) -> Properties:
    """Многоугольное сечение. Можно опустить последнюю замыкающую точку."""
    return Properties(**_core.properties(_ring(outer), [_ring(h) for h in holes]))


def torsion(outer: Coordinates, holes: Iterable[Coordinates] = (), *,
            open_profile: bool = False, elements: int = CATALOG_ELEMENTS) -> Torsion:
    """МКЭ по контуру. Для открытого профиля укажите open_profile=True для Iω."""
    return _torsion(_core.torsion(_ring(outer), [_ring(h) for h in holes],
                                  open_profile, elements))


def shear(outer: Coordinates, holes: Iterable[Coordinates] = (), *,
          nu: float = 0.0, elements: int = CATALOG_ELEMENTS) -> Shear:
    """Расчёт по многоугольному контуру с отверстиями."""
    return _shear(_core.shear([(_ring(outer), [_ring(h) for h in holes])], elements, nu), nu)


def shear_parts(parts: Iterable[Contour], *, nu: float = 0.0, elements: int = CATALOG_ELEMENTS) -> Shear:
    """Совместная работа однородных частей с общей гранью и без перекрытий."""
    paths = [(_ring(c.outer), [_ring(h) for h in c.holes]) for c in parts]
    return _shear(_core.shear(paths, elements, nu), nu)
