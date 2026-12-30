// La copia que la web guarda en el teléfono (public/sw.js). Se corre el archivo
// tal cual, con una caché y una red de mentira, como lo haría el navegador al
// encontrar una versión nueva: instalar, activar y después pedir páginas.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, it, expect, beforeEach } from "vitest";

const CODIGO = readFileSync(resolve(__dirname, "../public/sw.js"), "utf8");
const ORIGEN = "https://web.example";
const ENLACE_VIEJO = `${ORIGEN}/?server=https%3A%2F%2Fotro-servidor.example`;

const PUBLICADO: Record<string, string> = {
  "/": '<link href="/assets/nueva.css"><script src="/assets/nueva.js"></script>',
  "/assets/nueva.css": "css nuevo",
  "/assets/nueva.js": "js nuevo",
};

type Pedido = string | { url: string; method?: string; mode?: string };
const direccion = (p: Pedido) => new URL(typeof p === "string" ? p : p.url, ORIGEN).href;

let guardado: Map<string, Map<string, Response>>;
let conSenal: boolean;
let oyentes: Record<string, (e: unknown) => void>;

async function red(p: Pedido): Promise<Response> {
  if (!conSenal) throw new TypeError("sin señal");
  const cuerpo = PUBLICADO[new URL(direccion(p)).pathname];
  return cuerpo === undefined ? new Response("", { status: 404 }) : new Response(cuerpo);
}

function abrirCache(nombre: string) {
  if (!guardado.has(nombre)) guardado.set(nombre, new Map());
  const hojas = guardado.get(nombre)!;
  return {
    put: async (p: Pedido, r: Response) => void hojas.set(direccion(p), r),
    addAll: async (ps: string[]) => {
      const rs = await Promise.all(ps.map(red));
      if (rs.some((r) => !r.ok)) throw new TypeError("no se pudo guardar");
      ps.forEach((p, i) => hojas.set(direccion(p), rs[i]));
    },
  };
}

const caches = {
  open: async (nombre: string) => abrirCache(nombre),
  keys: async () => [...guardado.keys()],
  delete: async (nombre: string) => guardado.delete(nombre),
  match: async (p: Pedido) => {
    for (const hojas of guardado.values()) {
      const r = hojas.get(direccion(p));
      if (r) return r.clone();
    }
    return undefined;
  },
};

async function avisar(tipo: "install" | "activate"): Promise<void> {
  const esperas: Promise<unknown>[] = [];
  oyentes[tipo]({ waitUntil: (p: Promise<unknown>) => esperas.push(p) });
  await Promise.all(esperas);
}

async function actualizar(): Promise<void> {
  await avisar("install");
  await avisar("activate");
}

/** Lo que recibe la página al pedir `ruta`, o "error" si no abre. */
async function pedir(ruta: string, mode = "navigate"): Promise<string> {
  let respuesta: Promise<Response> | undefined;
  oyentes.fetch({
    request: { url: direccion(ruta), method: "GET", mode },
    respondWith: (r: Promise<Response>) => (respuesta = r),
  });
  const r = await respuesta!;
  return r.type === "error" ? "error" : r.text();
}

beforeEach(() => {
  guardado = new Map();
  conSenal = true;
  oyentes = {};
  const self = {
    addEventListener: (tipo: string, f: (e: unknown) => void) => (oyentes[tipo] = f),
    skipWaiting: async () => {},
    clients: { claim: async () => {} },
    location: new URL(`${ORIGEN}/sw.js`),
  };
  new Function("self", "caches", "fetch", CODIGO)(self, caches, red);
  abrirCache("rb-shell-v1").put(ENLACE_VIEJO, new Response("página vieja"));
});

describe("la copia guardada en el teléfono", () => {
  it("al actualizarse, un enlace viejo sin señal abre la página nueva", async () => {
    await actualizar();
    conSenal = false;
    expect(await pedir(ENLACE_VIEJO)).toBe(PUBLICADO["/"]);
  });

  it("recién actualizada, abre entera sin señal", async () => {
    await actualizar();
    conSenal = false;
    expect(await pedir("/")).toBe(PUBLICADO["/"]);
    expect(await pedir("/assets/nueva.js", "cors")).toBe("js nuevo");
    expect(await pedir("/assets/nueva.css", "no-cors")).toBe("css nuevo");
  });

  it("si la señal se corta al actualizar, la copia vieja se bota igual", async () => {
    conSenal = false;
    await actualizar();
    expect(await pedir(ENLACE_VIEJO)).toBe("error");
  });
});
