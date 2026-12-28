"""Расчёт на Rust из Python. Запуск после установки пакета — python sections.py."""
from argparse import ArgumentParser
from pathlib import Path

import rconcrete_sections as rs


# Геометрия входит в пример, поэтому его можно скачать отдельно от репозитория.
ANGLE_CODE = r"""
\parameters{b,h,t,R,r}
\require{t>0 && t<min(b,h) && R>=0 && r>=0}
\begin{outline}
    \moveto{0}{0}
    \lineto{b}{0}
    \lineto[fillet=r]{b}{t}
    \lineto[fillet=R]{t}{t}
    \lineto[fillet=r]{t}{h}
    \lineto{0}{h}
    \closepath
\end{outline}
\centroid{auto}
"""


def main():
    parser = ArgumentParser(description=__doc__)
    parser.add_argument("--plot", type=Path, help="Сохранить рисунок сборки в PNG или SVG")
    parser.add_argument("--elements", type=int, default=5000, help="Целевое число КЭ")
    args = parser.parse_args()
    print("RConcrete Sections", rs.__version__)
    # Готовые данные одиночного прокатного профиля читаются без решения МКЭ.
    beam = rs.profile("ibeam", "30Б1", standard="gost-35087-2024")
    nu = 0.3
    saved = beam.precomputed(nu=nu)
    print(f"{beam.name} · A = {beam.properties().A / 100:.3f} см²")
    if saved is not None:
        print(f"Из каталога · It = {saved.It / 1e4:.4f} см⁴")

    # Свойства вычисляются до замены дуг отрезками.
    dims = dict(b=100, h=100, t=8, R=12, r=4)
    angle = rs.rcs(ANGLE_CODE, dims, angle_step=2.5)
    print(f"Уголок из RCS · A = {angle.properties.A / 100:.3f} см²")

    # Полки двутавров соприкасаются торцами. Уголки ставим спинками друг к другу.
    half_width = beam.dimensions["b"] / 2
    top = beam.dimensions["h"] / 2
    beams = [beam.contour(2.5, center=(y, 0)) for y in (-half_width, half_width)]
    points = angle.contour.outer
    y0, z0 = map(min, zip(*points))
    right = rs.Contour(tuple((y-y0, top+(z-z0)) for y, z in points), ())
    left = rs.Contour(tuple((-y, z) for y, z in reversed(right.outer)), ())
    parts = [*beams, left, right]

    # Единую сетку, кручение и обе задачи сдвига решает ядро Rust через PyO3.
    result = rs.shear_parts(parts, elements=args.elements, nu=nu)
    print(f"2 × 30Б1 и 2 × 100×100×8 · ν = {nu} · КЭ {result.elements}")
    print(f"A = {result.A / 100:.3f} см² · It = {result.torsion.It / 1e4:.3f} см⁴")
    print(f"κy = {result.kappa_y:.5f} · κz = {result.kappa_z:.5f}")
    # При округлении центр симметричного профиля выводится без минуса у нуля.
    yc, zc, ys, zs = (round(v, 3) + 0.0 for v in (result.yc, result.zc, result.ys, result.zs))
    print(f"Центр тяжести ({yc:.3f}, {zc:.3f}) мм")
    print(f"Центр сдвига ({ys:.3f}, {zs:.3f}) мм")

    if args.plot:
        import matplotlib.pyplot as plt
        fig, ax = plt.subplots(figsize=(6, 6), layout="constrained")
        for part, color in zip(parts, ("#30729b", "#29a08c", "#e7a036", "#af5b46")):
            ax.fill(*zip(*part.outer), color=color, ec="#173853", lw=0.7)
        ax.scatter(result.yc, result.zc, facecolors="none", edgecolors="#192d47",
                   s=130, label="Центр тяжести")
        ax.scatter(result.ys, result.zs, marker="+", color="#ce3419",
                   s=100, label="Центр сдвига")
        ax.set(aspect="equal", xlabel="y, мм", ylabel="z, мм", title="2 × 30Б1 и 2 × 100×100×8")
        ax.legend(loc="upper center", bbox_to_anchor=(0.5, -0.12), ncol=2)
        fig.savefig(args.plot, dpi=150)
        plt.close(fig)


if __name__ == "__main__":
    # При перенаправлении вывода Windows может выбрать cp1251 без знаков см² и κ.
    import sys
    if hasattr(sys.stdout, "reconfigure") and not sys.stdout.isatty():
        sys.stdout.reconfigure(encoding="utf-8")
    main()
