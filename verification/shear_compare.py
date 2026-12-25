"""Run after shear_reference.py. Dimensions in mm, stresses under unit loads."""
from math import hypot, sqrt, isfinite
import csv
from concurrent.futures import ThreadPoolExecutor
import rconcrete_sections as rs
from shear_cases import cases, parts, ROOT


def evaluate(case):
    name,p,nu=case
    if p is None:
        outlines=[q.contour(2.5,center=center) for q,center in parts(name)]
        solve=lambda n: rs.shear_parts(outlines,nu=nu,elements=n)
    else:
        solve=lambda n: p.shear(nu=nu,elements=n)
    result=[]
    for n in (2400,9600):
        s=solve(n)
        assert abs(sum(part.A for part in s.parts) / s.A - 1)<1e-10
        result.append(dict(name=name,nu=nu,n=s.elements,A=s.A,ky=s.kappa_y,kz=s.kappa_z,
                         Asy=s.Asy,Asz=s.Asz,Cyz=s.Cyz,ys=s.ys,zs=s.zs,It=s.torsion.It,
                         residual=max(*s.residuals,s.torsion.residual),
                         Cyy1=s.parts[0].Cyy,Czz1=s.parts[0].Czz,
                         Cyy2=s.parts[1].Cyy if p is None else None,
                         Czz2=s.parts[1].Czz if p is None else None))
    return result


def compare(case, values, ref):
    base,row=values
    assert row["name"]==ref["name"]==case[0] and row["nu"]==float(ref["nu"])
    data=dict(row)
    for k in ("n","A","ky","kz","Asy","Asz","Cyz","ys","zs","It"):
        data["ref_"+k]=float(ref[k])
        data["base_"+k]=base[k]
    for k in ("ky","kz","Asy","Asz","It"):
        data[k+"_pct"]=100*(row[k]/float(ref[k])-1)
        data["base_"+k+"_pct"]=100*(base[k]/float(ref[k])-1)
        data["mesh_"+k+"_pct"]=100*(row[k]/base[k]-1)
    data["sc_mm"]=hypot(row["ys"]-float(ref["ys"]),row["zs"]-float(ref["zs"]))
    data["Cyz_delta"]=row["Cyz"]-float(ref["Cyz"])
    data["Cyz_scaled_pct"]=100*data["Cyz_delta"]*sqrt(float(ref["Asy"])*float(ref["Asz"]))
    assert all(isfinite(x) for x in data.values() if isinstance(x,float))
    return data


if __name__=="__main__":
    with (ROOT/"shear_reference.csv").open(encoding="utf-8-sig") as src:
        refs=list(csv.DictReader(src,delimiter=";"))
    tasks=list(cases())
    assert len(tasks)==len(refs)==49
    with (ROOT/"shear.csv").open("w",encoding="utf-8-sig",newline="") as out, ThreadPoolExecutor(3) as pool:
        for i,(case,v,r) in enumerate(zip(tasks,pool.map(evaluate,tasks),refs)):
            data=compare(case,v,r)
            if i==0:
                writer=csv.DictWriter(out,fieldnames=data.keys(),delimiter=";")
                writer.writeheader()
            writer.writerow(data)
            out.flush()
            print(i,case[0],*(round(data[k],6) for k in ("ky_pct","kz_pct","sc_mm")),flush=True)
