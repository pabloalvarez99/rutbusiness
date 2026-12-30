// @vitest-environment happy-dom
import { describe, expect, it, vi } from "vitest";

vi.mock("@tauri-apps/api/core", () => ({
  invoke: vi.fn(async () => {
    throw new Error("sin servidor en la prueba");
  }),
}));

import { renderBoletas } from "./boletas";
import { renderConfiguracion } from "./configuracion";
import { renderFacturas } from "./facturas";
import { renderLogin } from "./login";
import { SII_UNAVAILABLE } from "./sii";

const host = (): HTMLElement => {
  document.body.innerHTML = `<div id="h"></div>`;
  return document.querySelector<HTMLElement>("#h")!;
};

describe("envío al SII", () => {
  it.each([
    ["Boletas", renderBoletas],
    ["Facturas", renderFacturas],
  ])("%s dice que todavía no está disponible", (_nombre, render) => {
    const h = host();
    render(h, "http://prueba.invalid");
    expect(h.textContent).toContain(SII_UNAVAILABLE);
  });

  it("Configuración lo dice y no ofrece elegir el ambiente", () => {
    const h = host();
    renderConfiguracion(h, "http://prueba.invalid");
    h.querySelector<HTMLButtonElement>('.cfg-nav-item[data-section="sii"]')!.click();
    const panel = h.querySelector<HTMLElement>("#cfg-panel")!;
    expect(panel.textContent).toContain(SII_UNAVAILABLE);
    expect(panel.textContent).not.toMatch(/ambiente|sandbox|producción/i);
    expect(panel.querySelector("select")).toBeNull();
    expect(h.textContent).not.toMatch(/ambiente/i);
  });

  it("el ingreso no promete boleta ni factura SII", () => {
    const h = host();
    renderLogin(h, () => {});
    expect(h.textContent).not.toMatch(/SII/);
  });
});
