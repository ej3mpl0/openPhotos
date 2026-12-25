#!/usr/bin/env python3
"""Compara el inventario real de controles y regiones de un visor con Windows 1.1.0."""
import argparse
import csv
import math
import sys
from collections import defaultdict
from pathlib import Path

BASE = Path(__file__).resolve().parent / "referencia"
META = "state width height scale px_w px_h".split()
RECT = "x y w h".split()
COLUMNS = {
    "controls.tsv": META + ["z", "action"] + RECT + ["center_action"],
    "regions.tsv": META + ["region"] + RECT,
}
TOLERANCE = 0.001  # Solo cubre el redondeo de coordenadas exportadas a cuatro decimales.


def finite(n):
    v = float(n)
    if not math.isfinite(v):
        raise ValueError(f"valor no finito {n!r}")
    return v


def read(folder, name, args):
    rows = defaultdict(list)
    marks = set()
    file = folder / name
    with file.open("r", encoding="utf-8-sig", newline="") as stream:
        table = csv.DictReader(stream, delimiter="\t", strict=True)
        if table.fieldnames != COLUMNS[name]:
            raise ValueError(f"{name} requiere las columnas {COLUMNS[name]}")
        for i, r in enumerate(table, 2):
            try:
                if None in r or any(not v or not v.strip() for v in r.values()):
                    raise ValueError("columna inesperada o vacía")
                state = r["state"]
                w, h, scale, pw, ph = (int(r["width"]), int(r["height"]), finite(r["scale"]),
                                       int(r["px_w"]), int(r["px_h"]))
                if min(w, h, scale, pw, ph) <= 0:
                    raise ValueError("tamaño o escala inválidos")
                if (args.estado and state != args.estado) or (args.ancho and w != args.ancho):
                    continue
                case = (state, w, h, scale, pw, ph)
                x, y, width, height = (finite(r[k]) for k in RECT)
                if width < 0 or height < 0:
                    raise ValueError("rectángulo negativo")
                if name == "controls.tsv":
                    z = int(r["z"])
                    if z < 0 or (case, z) in marks:
                        raise ValueError("índice z negativo o repetido")
                    marks.add((case, z))
                ident = r.get("action", r.get("region"))
                rows[case + (ident,)].append(((x, y, width, height), r.get("center_action")))
            except (TypeError, ValueError, OverflowError) as error:
                raise ValueError(f"{name}, línea {i}, {error}") from error
    return rows


def compare(args):
    mismatches = checked = 0
    cases = set()
    for name in COLUMNS:
        expected = read(BASE, name, args)
        if not expected:
            raise ValueError(f"el filtro no corresponde a ningún caso de {name}")
        actual = read(args.directorio, name, args)
        for key in sorted(expected.keys() | actual.keys()):
            state, w, h, scale, pw, ph, ident = key
            label = f"{state} {w}x{h} @{scale:g} ({pw}x{ph}) {ident}"
            cases.add(key[:6])
            left, right = expected[key], actual[key]
            if len(left) != len(right):
                if mismatches < args.limite:
                    print(f"{label} · se esperaban {len(left)} y hay {len(right)}")
                mismatches += max(len(left), len(right))
                continue
            # Un control repetido se identifica por su posición, nunca por el orden del archivo.
            for (box, action), (candidate, hit) in zip(sorted(left), sorted(right)):
                checked += 1
                if any(abs(x - y) > TOLERANCE for x, y in zip(box, candidate)) or action != hit:
                    if mismatches < args.limite:
                        print(f"{label} · referencia {box} {action or ''} · resultado {candidate} {hit or ''}")
                    mismatches += 1
    print(f"{len(cases)} escenarios · {checked} filas emparejadas · {mismatches} discrepancias")
    if args.estado or args.ancho:
        print("Verificación parcial por filtro.")
    if args.directorio.resolve() == BASE.resolve():
        print("Autocomprobación de la referencia. Falta comparar la implementación.")
    return int(mismatches > 0)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("directorio", type=Path, help="Carpeta con controls.tsv y regions.tsv del visor")
    parser.add_argument("--estado", help="Ejemplo de filtro parcial, 15-photo-clean")
    parser.add_argument("--ancho", type=int, help="Ancho lógico de un caso")
    parser.add_argument("--limite", type=int, default=20, help="Número de discrepancias que se muestran")
    args = parser.parse_args()
    try:
        return compare(args)
    except (OSError, ValueError, csv.Error) as error:
        print(f"Error al leer la prueba. {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
