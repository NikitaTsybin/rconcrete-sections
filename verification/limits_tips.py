"""Independent check of shear near the tips of the common edge, in mm."""
import csv
from pathlib import Path
from shapely.geometry import Polygon
from limits_reference import solver, solve_sparse, reference


def contact(length, ratio):
    # Re-entrant corners at (0, ±h). Seed the exterior edges, not the seam.
    h = length / 2
    d = length / ratio
    points = [(-50, h-100), (0, h-100), (0, -h-d), (0, -h), (d, -h), (50, -h)]
    return Polygon(points + [(-x, -y) for x, y in points])


if __name__ == "__main__":
    solver.sp_solve = solve_sparse
    with Path(__file__).with_name("limits_tips.csv").open("w", newline="", encoding="utf-8-sig") as file:
        writer = None
        for length in (10, 1, .1, .01, .001):
            for ratio in (32, 128):
                shape = contact(length, ratio)
                assert abs(shape.area-10000) < 1e-8
                row = reference("parts", length, 5000, shape)
                row["division"] = ratio
                if writer is None:
                    writer = csv.DictWriter(file, row.keys(), delimiter=";")
                    writer.writeheader()
                writer.writerow(row)
                file.flush()
                print(length, ratio, row["elements"], flush=True)
