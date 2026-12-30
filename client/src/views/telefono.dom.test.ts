// @vitest-environment happy-dom
//
// La app en un teléfono: el menú se abre y se cierra con un botón que lo dice,
// «Cobrar» mide 56 px y lo marcado `hidden` no se ve. Se monta la cáscara real
// y se cargan las hojas de estilo reales, en el orden en que llegan al
// navegador. Solo se simula `invoke`, el borde con el servidor.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

import { renderShell } from "./shell";

const css = (ruta: string) => readFileSync(resolve(__dirname, "..", ruta), "utf8");
const HOJAS = ["brand.css", "styles.css", "views/rutbrand.css"].map(css);

let alCambiarAncho: ((e: { matches: boolean }) => void)[];

beforeEach(() => {
  localStorage.clear();
  // El servidor nunca contesta: acá importa la cáscara, no los datos.
  invoke.mockReset().mockReturnValue(new Promise(() => {}));
  vi.stubGlobal("setInterval", vi.fn());
  alCambiarAncho = [];
  vi.stubGlobal("matchMedia", (media: string) => ({
    media,
    matches: true,
    addEventListener: (_: string, f: (e: { matches: boolean }) => void) => alCambiarAncho.push(f),
    removeEventListener: () => {},
  }));
  document.head.innerHTML = "";
  document.body.innerHTML = `<div id="app"></div>`;
  renderShell(uno("#app"), { user_id: "user:1", tenant_id: "tenant:puesto", roles: ["owner"] } as never, "http://s", () => {});
});
afterEach(() => vi.unstubAllGlobals());

function uno<T extends HTMLElement = HTMLElement>(s: string): T {
  const el = document.querySelector<T>(s);
  if (!el) throw new Error(`no está ${s}`);
  return el;
}
const boton = () => uno<HTMLButtonElement>("#nav-toggle");
const seccion = (id: string) => uno<HTMLButtonElement>(`.nav-item[data-nav="${id}"]`);
const abierto = () => boton().getAttribute("aria-expanded") === "true";
const tecla = (key: string, donde: EventTarget = document) =>
  donde.dispatchEvent(new KeyboardEvent("keydown", { key, bubbles: true, cancelable: true }));

describe("menú en el teléfono", () => {
  it("parte cerrado, con un botón que dice qué es y qué controla", () => {
    expect(boton().textContent).toMatch(/menú/i);
    expect(boton().getAttribute("aria-controls")).toBe(uno(".sidebar").id);
    expect(abierto()).toBe(false);
    expect(uno(".content").hasAttribute("inert")).toBe(false);
  });

  it("al abrir lleva el foco adentro y deja quieto lo de atrás", () => {
    boton().click();
    expect(abierto()).toBe(true);
    expect(uno(".shell").classList.contains("nav-open")).toBe(true);
    expect(document.activeElement).toBe(seccion("dashboard"));
    expect(uno(".content").hasAttribute("inert")).toBe(true);
  });

  it("Escape cierra y devuelve el foco al botón", () => {
    boton().click();
    tecla("Escape");
    expect(abierto()).toBe(false);
    expect(uno(".content").hasAttribute("inert")).toBe(false);
    expect(document.activeElement).toBe(boton());
  });

  it("no toca un Escape que ya usó otra ventana", () => {
    boton().click();
    const usada = new KeyboardEvent("keydown", { key: "Escape", cancelable: true });
    usada.preventDefault();
    document.dispatchEvent(usada);
    expect(abierto()).toBe(true);
  });

  it("el mismo botón y tocar afuera también cierran", () => {
    boton().click();
    boton().click();
    expect(abierto()).toBe(false);
    boton().click();
    uno(".nav-scrim").click();
    expect(abierto()).toBe(false);
  });

  it("elegir una sección la muestra y cierra; elegir la actual solo cierra", () => {
    boton().click();
    seccion("caja").click();
    expect(abierto()).toBe(false);
    expect(document.querySelector(".view-caja")).not.toBeNull();
    boton().click();
    seccion("caja").click();
    expect(abierto()).toBe(false);
  });

  it("la caja de búsqueda de Vender recibe el foco aunque se llegue por el menú", () => {
    boton().click();
    seccion("pos").click();
    expect(document.activeElement).toBe(uno("#pos-search"));
  });

  it("un salto por programa con el menú cerrado no roba el foco", () => {
    seccion("caja").click();
    expect(document.activeElement).not.toBe(boton());
  });

  it("si la pantalla se agranda con el menú abierto, nada queda trabado", () => {
    boton().click();
    alCambiarAncho.forEach((f) => f({ matches: false }));
    expect(abierto()).toBe(false);
    expect(uno(".content").hasAttribute("inert")).toBe(false);
  });
});

describe("escuchas de la sesión", () => {
  /** Cuántas escuchas de `tipo` siguen vivas en `donde`: puestas, menos las
   *  quitadas a mano o por su señal. */
  function vigilar(donde: EventTarget, tipo: string): () => number {
    const vivas = new Set<unknown>();
    const poner = donde.addEventListener.bind(donde);
    const quitar = donde.removeEventListener.bind(donde);
    vi.spyOn(donde, "addEventListener").mockImplementation((t: string, f: any, o?: any) => {
      if (t === tipo) {
        vivas.add(f);
        o?.signal?.addEventListener("abort", () => vivas.delete(f));
      }
      poner(t, f, o);
    });
    vi.spyOn(donde, "removeEventListener").mockImplementation((t: string, f: any, o?: any) => {
      if (t === tipo) vivas.delete(f);
      quitar(t, f, o);
    });
    return () => vivas.size;
  }
  afterEach(() => vi.restoreAllMocks());

  it("entrar y salir varias veces no las junta", async () => {
    const ancho = new EventTarget();
    vi.stubGlobal("matchMedia", () => ancho);
    const teclado = vigilar(document, "keydown");
    const sucursal = vigilar(window, "sucursal-cambiada");
    const corte = vigilar(ancho, "change");
    invoke.mockImplementation((orden: string) =>
      orden === "logout" ? Promise.resolve() : new Promise(() => {}),
    );
    for (let i = 0; i < 4; i++) {
      const salir = vi.fn();
      renderShell(uno("#app"), { user_id: "user:1", tenant_id: "tenant:puesto", roles: ["owner"] } as never, "http://s", salir);
      expect([teclado(), sucursal(), corte()]).toEqual([1, 1, 1]);
      uno<HTMLButtonElement>("#logout").click();
      await vi.waitFor(() => expect(salir).toHaveBeenCalledOnce());
      expect([teclado(), sucursal(), corte()]).toEqual([0, 0, 0]);
    }
  });
});

describe("hojas de estilo", () => {
  beforeEach(() => {
    (window as never as { happyDOM: { setViewport(v: object): void } }).happyDOM.setViewport({ width: 390, height: 740 });
    for (const hoja of HOJAS) {
      const s = document.createElement("style");
      // happy-dom no lee un @media con coma: se le deja la mitad del ancho.
      s.textContent = hoja.replace(/@import[^;]+;/g, "").replace(/\(pointer: coarse\), (?=\(max-width)/g, "");
      document.head.append(s);
    }
    seccion("pos").click();
  });

  it("«Cobrar» mide al menos 56 px de alto", () => {
    expect(getComputedStyle(uno("#pos-charge")).minHeight).toBe("56px");
  });

  it("nada marcado hidden se ve, tampoco el pago mixto", () => {
    expect(uno("#pos-split").hidden).toBe(true);
    const aLaVista = Array.from(document.querySelectorAll<HTMLElement>("[hidden]"))
      .filter((e) => getComputedStyle(e).display !== "none")
      .map((e) => e.id || e.className);
    expect(aLaVista).toEqual([]);
  });

  it("al elegir Mixto sus campos sí aparecen", () => {
    uno('.pos-method[data-method="pos_mixed"]').click();
    expect(getComputedStyle(uno("#pos-split")).display).not.toBe("none");
  });
});
