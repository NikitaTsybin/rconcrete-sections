"""Compute reference values independently of the new Rust shear solver."""
import csv
from shapely import affinity
from shapely.geometry import box
from shapely.ops import unary_union
from sectionproperties.analysis.section import Section
from sectionproperties.pre import Material
from sectionproperties.pre.geometry import Geometry
from compare import reference_geometry
from shear_cases import cases, parts, ROOT


def centered(p):
    if p.family == "rectangle":
        b, h = (p.dimensions[k] for k in ("b","h"))
        return box(-b/2,-h/2,b/2,h/2)
    g = reference_geometry(p).geom
    a,b,c,d = g.bounds
    return affinity.translate(g, -(a+c)/2, -(b+d)/2)


def solve(name, p, nu):
    if p is None:
        poly = unary_union([affinity.translate(centered(q),*center) for q,center in parts(name)])
    else:
        poly = centered(p)
    assert poly.geom_type == "Polygon"
    geo = Geometry(poly, material=Material("unit",1.,nu,1.,1.,"grey")) if nu else Geometry(poly)
    geo.create_mesh(mesh_sizes=1.6*poly.area/2400)
    sec = Section(geo)
    sec.calculate_geometric_properties()
    sec.calculate_warping_properties()
    props = sec.section_props
    ay,az = props.a_sx,props.a_sy
    ys,zs = sec.get_sc()
    a = sec.get_area()
    return dict(name=name,nu=nu,n=len(sec.elements),A=a,ky=ay/a,kz=az/a,Asy=ay,Asz=az,
                Cyz=1./props.a_sxy,ys=ys,zs=zs,It=props.j)


if __name__ == "__main__":
    with (ROOT/"shear_reference.csv").open("w",encoding="utf-8-sig",newline="") as out:
        for i, args in enumerate(cases()):
            row = solve(*args)
            if not i:
                writer = csv.DictWriter(out,fieldnames=row.keys(),delimiter=";")
                writer.writeheader()
            writer.writerow(row)
            out.flush()
            print(i, row["name"], row["ky"],row["kz"],flush=True)
