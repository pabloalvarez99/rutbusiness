// @vitest-environment happy-dom
//
// La web embebida (/app, crates/api/static/index.html) habla solo con el
// servidor que la entrega. Se lee la página del disco, se corre su script tal
// cual y se entra con una cuenta inventada: todo pedido va al origen propio.
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";

const HTML = readFileSync(resolve(__dirname, "../../crates/api/static/index.html"), "utf8");
const OTRO = "https://otro-servidor.example";

const fetchMock = vi.fn();

function json(body: unknown, status = 200): Response {
  return new Response(JSON.stringify(body), {
    status,
    headers: { "Content-Type": "application/json" },
  });
}

/** Servidor falso: responde igual en cualquier origen, así un pedido que se
 *  vaya a otro lado no se corta en el primero. */
async function servidorFalso(input: string): Promise<Response> {
  const { pathname } = new URL(input, location.href);
  if (pathname === "/health/ready") return json({ checks: { db: "ok" } });
  if (pathname === "/api/v1/setup/status") return json({ needs_setup: false });
  if (pathname === "/api/v1/login") return json({ token: "ficha-inventada" });
  if (pathname === "/api/v1/me") return json({ sub: "user:1", tenant_id: "tenant:t1", roles: ["owner"] });
  return json({ error: { message: "sin datos" } }, 404);
}

/** Abre la página en `ruta` y corre su script principal. */
function abrirApp(ruta: string): void {
  history.replaceState(null, "", ruta);
  const page = new DOMParser().parseFromString(HTML, "text/html");
  const script = Array.from(page.querySelectorAll("body script"))
    .map((s) => s.textContent ?? "")
    .join("\n");
  expect(script).toContain("doLogin");
  page.querySelectorAll("script").forEach((s) => s.remove());
  document.body.innerHTML = page.body.innerHTML;
  new Function(script)();
}

async function entrar(): Promise<void> {
  await vi.waitFor(() => expect(document.querySelector("#l-go")).not.toBeNull());
  const campo = (id: string) => document.querySelector<HTMLInputElement>(id)!;
  campo("#l-tenant").value = "puesto-inventado";
  campo("#l-email").value = "rosa@ejemplo.cl";
  campo("#l-pass").value = "clave-inventada";
  document.querySelector<HTMLButtonElement>("#l-go")!.click();
  // La cáscara con el menú solo aparece tras una entrada correcta.
  await vi.waitFor(() => expect(document.querySelector("#nav")).not.toBeNull());
}

const pedidos = () => fetchMock.mock.calls.map((c) => new URL(String(c[0]), location.href));

function todoAlPropio(): void {
  const rutas = pedidos().map((u) => u.pathname);
  expect(rutas).toContain("/health/ready");
  expect(rutas).toContain("/api/v1/setup/status");
  expect(rutas).toContain("/api/v1/login");
  expect(rutas).toContain("/api/v1/me");
  expect([...new Set(pedidos().map((u) => u.origin))]).toEqual([location.origin]);
}

beforeEach(() => {
  localStorage.clear();
  sessionStorage.clear();
  fetchMock.mockReset().mockImplementation(servidorFalso);
  vi.stubGlobal("fetch", fetchMock);
  // El latido de estado (setInterval) no aporta acá y dejaría relojes vivos.
  vi.stubGlobal("setInterval", vi.fn());
});

afterEach(() => {
  vi.unstubAllGlobals();
});

describe("/app usa solo su propio servidor", () => {
  it("sin parámetros ni nada guardado, entra igual", async () => {
    abrirApp("/app");
    await entrar();
    todoAlPropio();
  });

  it("con `?api=` de otro lado, todo va al propio y no queda guardado", async () => {
    abrirApp(`/app?api=${encodeURIComponent(OTRO)}`);
    await entrar();
    todoAlPropio();
    expect(localStorage.getItem("rb_api")).toBeNull();
  });

  it("con otra dirección ya guardada, todo va al propio y se borra", async () => {
    localStorage.setItem("rb_api", OTRO);
    abrirApp("/app");
    await entrar();
    todoAlPropio();
    expect(localStorage.getItem("rb_api")).toBeNull();
  });
});
