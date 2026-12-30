#!/usr/bin/env python3
"""Genera THIRD_PARTY_NOTICES.md con los textos de licencia de las dependencias.

Uso, desde la raíz del repo (antes: `cd client && npm ci`):
    CARGO_ABOUT=/ruta/a/cargo-about python3 scripts/avisos-terceros.py
"""
import json
import os
import pathlib
import subprocess

RAIZ = pathlib.Path(__file__).resolve().parent.parent
ABOUT = os.environ.get("CARGO_ABOUT", "cargo-about")


def rust():
    """(id de licencia, texto) -> conjunto de "crate versión"."""
    textos = {}
    for manifiesto in ("Cargo.toml", "client/src-tauri/Cargo.toml"):
        salida = subprocess.run(
            [ABOUT, "generate", "--config", "about.toml", "--fail", "--format", "json",
             "--manifest-path", manifiesto],
            cwd=RAIZ, check=True, capture_output=True, text=True,
        ).stdout
        for lic in json.loads(salida)["licenses"]:
            clave = (lic["id"], lic["text"].replace("\r\n", "\n").strip())
            usan = textos.setdefault(clave, set())
            for uso in lic["used_by"]:
                usan.add(f'{uso["crate"]["name"]} {uso["crate"]["version"]}')
    return textos


def npm():
    """Solo las dependencias que viajan en la aplicación (no las de desarrollo)."""
    cliente = RAIZ / "client"
    paquetes = json.loads((cliente / "package-lock.json").read_text())["packages"]
    for ruta, datos in sorted(paquetes.items()):
        if not ruta or datos.get("dev"):
            continue
        carpeta = cliente / ruta
        if not carpeta.is_dir():
            raise SystemExit(f"falta {ruta}: corre `npm ci` en client/")
        archivos = sorted(f for f in carpeta.iterdir()
                          if f.name.upper().startswith(("LICENSE", "LICENCE", "COPYING")))
        textos = [f.read_text(errors="replace").strip() for f in archivos]
        yield ruta.split("node_modules/")[-1], datos["version"], datos.get("license", "?"), textos


def main():
    lineas = [
        "# Avisos de terceros",
        "",
        "Generado por `scripts/avisos-terceros.py`. No editar a mano.",
        "",
        "Cada dependencia conserva su licencia. SurrealDB (BSL 1.1) no es open source: ver NOTICE.",
        "",
        "## Android",
        "",
        "Dependencias directas de `client-android/gradle/libs.versions.toml`. Las transitivas no",
        "se listan aquí.",
        "",
        "- AndroidX, Jetpack Compose, CameraX, Kotlin, kotlinx, Ktor y ZXing: Apache-2.0.",
        "- ML Kit Barcode Scanning: términos de ML Kit de Google (propietario).",
        "- googleid y Credentials Play Services: términos del SDK de Android de Google (propietario).",
        "- Public Sans: OFL 1.1, en `client-android/design/licenses/`.",
        "",
        "## npm (web y escritorio)",
        "",
    ]
    for nombre, version, licencia, textos in npm():
        lineas += [f"### {nombre} {version} ({licencia})", ""]
        for texto in textos:
            lineas += ["~~~~text", texto, "~~~~", ""]
    lineas += ["## Rust (servidor y escritorio)", ""]
    for (ident, texto), usan in sorted(rust().items(), key=lambda t: (t[0][0], sorted(t[1]))):
        lineas += [f"### {ident}", "", "Usada por: " + ", ".join(sorted(usan)) + ".", "",
                   "~~~~text", texto, "~~~~", ""]
    limpio = "\n".join(linea.rstrip() for linea in "\n".join(lineas).split("\n"))
    (RAIZ / "THIRD_PARTY_NOTICES.md").write_text(limpio.rstrip() + "\n")


if __name__ == "__main__":
    main()
