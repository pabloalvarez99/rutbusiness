# Marca y sistema de diseño

- `rutbusiness-ui.html`: maqueta de referencia (ingreso, menú y panel, en claro y
  oscuro). Se abre en el navegador; la app no la importa.
- [`../src/brand.css`](../src/brand.css): tokens `--rb-*` y componentes base
  (`.rb-btn`, `.rb-input`, `.rb-card`, `.rb-kpi`, `.rb-pill`, `.rb-nav`,
  `.rb-table`). La app lo importa en `main.ts`.

El tema se elige con `document.documentElement.dataset.theme` (`dark` o `light`).

## Paleta y tipografía

- Base grafito (`--rb-bg`, `--rb-surface`), acento esmeralda (`--rb-brand`), ámbar
  para alertas (`--rb-amber`), `--rb-danger` y `--rb-info`.
- RUT, montos y folios en monoespaciada (`.rb-num`, `--rb-ff-mono`).
- Títulos en Fraunces (`.rb-display`), interfaz en IBM Plex Sans.

Las secciones propias de un rubro (por ejemplo, recetas) se muestran u ocultan
según `business.vertical`; ver [`../src/vertical.ts`](../src/vertical.ts).
