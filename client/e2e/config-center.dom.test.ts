// @vitest-environment happy-dom
//
// Centro de Configuración e2e.
//
// Pending DOM assertions for the config hub (nav + per-section cards, human
// labels, search-in-settings, save feedback) against
// `renderConfiguracion(host, serverUrl)`. Kept as `it.todo` so they never go
// red.
import { describe, it } from "vitest";

describe("Centro de Configuración (config hub)", () => {
  it.todo("renders a lateral nav with the planned sections (Negocio, Usuarios, SII, Respaldo, Licencia, Preferencias, Agente)");
  it.todo("shows human labels, never the raw admin_setting cfg-key");
  it.todo("filters sections/fields via the in-settings search box");
  it.todo("saves a setting and surfaces clear success feedback (not bare text)");
  it.todo("validates inline and blocks an invalid value with a readable message");
  it.todo("mounts the rubro selector inside the hub");
  it.todo("renders empty/loading/error through the ui.ts design-system helpers");
});
