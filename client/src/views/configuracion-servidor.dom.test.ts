// @vitest-environment happy-dom
//
// La web usa siempre su propio servidor, así que Configuración no ofrece
// elegirlo. El programa de escritorio lo sigue ofreciendo y guardando.
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";

const guardar = vi.hoisted(() => vi.fn());
vi.mock("../api", () => ({
  getSetting: async () => null,
  setSetting: async () => {},
  serverHealth: async () => ({ status: "ok", db: "ok", reachable: true }),
  storedServerUrl: () => "http://192.168.1.50:8080",
  rememberServerUrl: guardar,
  thermalPrinterName: () => "",
  thermalWidth58: () => false,
  openDrawerEnabled: () => false,
}));

async function abrir(modo: "web" | "production"): Promise<void> {
  vi.resetModules();
  vi.stubEnv("MODE", modo);
  document.body.innerHTML = '<div id="host"></div>';
  const { renderConfiguracion } = await import("./configuracion");
  renderConfiguracion(document.querySelector<HTMLElement>("#host")!, "https://propio.example");
}

const boton = (selector: string) => document.querySelector<HTMLButtonElement>(selector)!;
const abrirPreferencias = () => boton('.cfg-nav-item[data-section="preferencias"]').click();
const tarjetas = () => [...document.querySelectorAll(".cfg-card-title")].map((t) => t.textContent);

function buscar(texto: string): string[] {
  const campo = document.querySelector<HTMLInputElement>("#cfg-search")!;
  campo.value = texto;
  campo.dispatchEvent(new Event("input"));
  return [...document.querySelectorAll(".cfg-hit-chip")].map((c) => c.textContent ?? "");
}

beforeEach(() => {
  guardar.mockReset();
  localStorage.clear();
});
afterEach(() => vi.unstubAllEnvs());

describe("Configuración en la web", () => {
  it("no muestra «Conexión al servidor», y lo demás sigue funcionando", async () => {
    await abrir("web");
    abrirPreferencias();
    expect(tarjetas()).toEqual(["Apariencia e idioma", "Impresora térmica (POS)", "Telemetría anónima"]);

    const tema = document.querySelector<HTMLSelectElement>("#cfg-theme")!;
    tema.value = "light";
    tema.dispatchEvent(new Event("change"));
    expect(document.documentElement.dataset.theme).toBe("light");
  });

  it("no la nombra en el menú ni en el buscador", async () => {
    await abrir("web");
    expect(boton('.cfg-nav-item[data-section="preferencias"]').textContent).not.toMatch(/servidor/i);
    expect(buscar("servidor")).toEqual([]);
    expect(buscar("apariencia")).toEqual(["Tema"]);
  });
});

describe("Configuración en el programa de escritorio", () => {
  it("muestra «Conexión al servidor», la encuentra y la guarda", async () => {
    await abrir("production");
    expect(buscar("servidor")).toEqual(["Conexión al servidor"]);
    boton(".cfg-hit-chip").click();
    expect(tarjetas()).toContain("Conexión al servidor");

    const campo = document.querySelector<HTMLInputElement>("#cfg-server-url")!;
    expect(campo.value).toBe("http://192.168.1.50:8080");
    campo.value = "http://192.168.1.60:8080";
    boton("#cfg-server-save").click();
    expect(guardar).toHaveBeenCalledWith("http://192.168.1.60:8080");
  });
});
