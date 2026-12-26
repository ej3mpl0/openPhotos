#!/usr/bin/env python3
"""Mide el marcador interno de primer dibujo de dos compilaciones locales de OpenPhotos."""
import argparse
import hashlib
import json
import math
import os
import platform
import random
import statistics
import subprocess
import sys
import tempfile
import time
from pathlib import Path


def digest(path):
    h = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            h.update(chunk)
    return h.hexdigest()


def one(exe, photo):
    with tempfile.TemporaryDirectory(prefix="opbench-") as work:
        marker = Path(work) / "draw.txt"
        env = dict(os.environ, OPENPHOTOS_BENCH_OUT=str(marker), OPENPHOTOS_BENCH_QUIT="1")
        env.pop("OPENPHOTOS_SCAN_DELAY", None)
        args = [str(exe), str(photo)]
        start = time.time_ns() / 1e6
        mono = time.monotonic_ns()
        subprocess.run(args, env=env, check=True, timeout=45, stdout=subprocess.DEVNULL,
                       stderr=subprocess.DEVNULL, stdin=subprocess.DEVNULL)
        elapsed = (time.monotonic_ns() - mono) / 1e6
        wall = time.time_ns() / 1e6 - start
        dt = float(marker.read_text(encoding="utf-8").strip().replace(",", ".")) - start
        if not math.isfinite(dt) or abs(wall - elapsed) > 10 or not 0 < dt <= elapsed + 10:
            raise ValueError("Reloj o marcador incompatible")
        return round(dt, 3)


def analyze(pairs):
    med = statistics.median
    n = len(pairs)
    samples = {k: sorted(p[k] for p in pairs) for k in "AB"}
    d = [p["B"] - p["A"] for p in pairs]
    rng = random.Random(42)
    boot = sorted(med(rng.choices(d, k=n)) for _ in range(10000))
    lo, hi = boot[249], boot[9749]
    a, b = (med(samples[k]) for k in "AB")
    def rounded(x):
        return round(x, 4)
    return {
        "n": n,
        "mediana_ms": {"A": rounded(a), "B": rounded(b)},
        "p95_rango_mas_proximo_ms": {k: samples[k][math.ceil(n * .95) - 1] for k in "AB"},
        "diferencia_de_medianas_B_menos_A_ms": rounded(b - a),
        "mediana_de_diferencias_Bi_menos_Ai_ms": rounded(med(d)),
        "ic95_bootstrap_mediana_de_diferencias_ms": [rounded(lo), rounded(hi)],
        "ic_incluye_cero": lo <= 0 <= hi,
        "ahorro_segun_medianas_pct": rounded(100 * (a - b) / a) if a > 0 else None,
    }


def measure(exes, photo, count):
    pairs, errors = [], []
    for i in range(-1, count):  # El primer par solo calienta la caché.
        order = "AB" if i % 2 == 0 else "BA"
        row = {"orden": order, "par": i + 1}
        for key in order:
            try:
                row[key] = one(exes[key], photo)
            except (OSError, ValueError, subprocess.SubprocessError) as err:
                errors.append({"par": i + 1, "app": key, "error": type(err).__name__})
        if i >= 0:
            pairs.append(row)
        if errors and (i < 0 or len(errors) >= 3):
            break
    report = {"pares_ms": pairs, "fallos": errors, "pares_solicitados": count}
    if not errors and len(pairs) == count:
        report["resumen"] = analyze(pairs)
    return report


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("base", type=Path, help="Paquete .app de referencia")
    parser.add_argument("candidata", type=Path, help="Paquete .app de la candidata")
    parser.add_argument("foto", type=Path, help="Foto local de prueba")
    parser.add_argument("--pares", type=int, default=30)
    args = parser.parse_args()
    if sys.platform != "darwin":
        parser.error("Ejecutar en un Mac con sesión gráfica.")
    if args.pares < 30 or args.pares % 2:
        parser.error("Elige un número par de parejas, mínimo 30.")
    exes = {k: path / "Contents" / "MacOS" / "OpenPhotos"
            for k, path in (("A", args.base), ("B", args.candidata))}
    if not args.foto.is_file() or not all(p.is_file() and os.access(p, os.X_OK) for p in exes.values()):
        parser.error("Comprueba los dos paquetes y la foto local.")
    if exes["A"].samefile(exes["B"]):
        parser.error("Usa dos compilaciones independientes.")
    machine = platform.machine()
    if machine not in ("arm64", "x86_64"):
        parser.error("Arquitectura de proceso inesperada.")
    for p in exes.values():
        archs = subprocess.check_output(["xcrun", "lipo", "-archs", str(p)], text=True).split()
        if archs != [machine]:
            parser.error("Los dos ejecutables deben ser de una sola arquitectura y coincidir con Python.")
    report = {
        "metrica": "primer dibujo interno tras lanzar el ejecutable con caches calientes",
        "arquitectura_proceso": machine,
        "macos": platform.mac_ver()[0],
        "sha256": {k: digest(v) for k, v in {**exes, "foto": args.foto}.items()},
    }
    report.update(measure(exes, args.foto.resolve(), args.pares))
    print(json.dumps(report, indent=2, allow_nan=False))
    return int(bool(report["fallos"]))


if __name__ == "__main__":
    sys.exit(main())
