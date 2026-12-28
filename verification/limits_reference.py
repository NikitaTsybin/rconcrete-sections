"""Independent check on straight-edged benchmark sections, using sectionproperties."""
import csv
from importlib.metadata import version
from pathlib import Path
from shapely.geometry import box
from shapely.ops import unary_union
from sectionproperties.analysis.section import Section
from sectionproperties.analysis import solver
from scipy.sparse.linalg import splu
from sectionproperties.pre import Material
from sectionproperties.pre.geometry import Geometry


def solve_sparse(A, b):
    # Limit fill from the Lagrange multiplier row on slender sections.
    # Same stiffness matrix, load and multipliers as sectionproperties.
    return splu(A, permc_spec="MMD_AT_PLUS_A", diag_pivot_thresh=1e-5).solve(b)


def reference(case, value, target, shape=None):
    if case == "angle":
        shape = unary_union([box(0, 0, value, 100), box(0, 0, 100, value)])
    elif case == "square":
        shape = box(-50, -50, 50, 50).difference(box(-50+value, -50+value, 50-value, 50-value))
    elif shape is None:
        h = value/2
        shape = unary_union([box(-50, h-100, 0, h), box(0, -h, 50, 100-h)])
    assert shape.geom_type == "Polygon" and shape.is_valid
    nu = 0. if case == "angle" else 0.3
    g = Geometry(shape, material=Material("unit", 1., nu, 1., 1., "grey"))
    g.create_mesh(mesh_sizes=1.6*shape.area/target)
    section = Section(g)
    section.calculate_geometric_properties()
    section.calculate_warping_properties()
    v = section.section_props
    return dict(case=case, parameter=value, n_target=target, elements=len(section.elements),
                nu=nu, It=v.j, Iomega=v.gamma if case == "angle" else None,
                Cyy=1./v.a_sx, Czz=1./v.a_sy, Cyz=1./v.a_sxy, version=version("sectionproperties"))


if __name__ == "__main__":
    solver.sp_solve = solve_sparse
    with Path(__file__).with_name("limits_reference.csv").open("w", newline="", encoding="utf-8-sig") as file:
        writer = None
        for case, values in [("angle", [5, 2, 1]), ("parts", [10, 1, .1, .01, .001]), ("square", [2, 1, .5, .2])]:
            for value in values:
                for target in [5000, 10000]:
                    row = reference(case, value, target)
                    if writer is None:
                        writer = csv.DictWriter(file, row.keys(), delimiter=";")
                        writer.writeheader()
                    writer.writerow(row)
                    file.flush()
                    print(case, value, target, row["elements"], flush=True)
