// @vitest-environment happy-dom
//
// La web entra siempre a su propio servidor; el programa de escritorio sigue
// eligiendo y recordando el suyo. Cada `abrir*` recarga los módulos desde cero,
// como lo haría el navegador (o el programa) al abrirse: en la web
// `@tauri-apps/api/core` es web-transport (el mismo alias de vite.config.ts) y
// en escritorio es el puente nativo, acá de mentira.
import { describe, it, expect, vi, beforeEach, afterEach } from "vitest";

const PROPIO = "https://propio.example";
const OTRO = "https://otro-servidor.example";
const GUARDADO = "pharma:last-server";

const fetchMock = vi.fn();
const nativo = vi.fn();
let necesitaCuenta = false;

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
  if (pathname === "/api/v1/setup/status") return json({ needs_setup: necesitaCuenta });
  if (pathname === "/api/v1/login") return json({ token: "ficha-inventada", expires_in: 3600 });
  if (pathname === "/api/v1/setup")
    return json({ token: "ficha-inventada", expires_in: 3600, tenant_slug: "puesto-inventado" });
  if (pathname === "/api/v1/me") return json({ sub: "user:1", tenant_id: "tenant:t1", roles: ["owner"] });
  return json({ error: { code: "NOT_FOUND", message: "sin datos" } }, 404);
}

async function puenteFalso(cmd: string): Promise<unknown> {
  if (cmd === "setup_status") return { needs_setup: false };
  if (cmd === "login")
    return { user_id: "user:1", tenant_id: "tenant:t1", roles: ["owner"], expires_in: 3600 };
  throw `comando inesperado: ${cmd}`;
}

const onSuccess = vi.fn();

async function pintarLogin(): Promise<void> {
  onSuccess.mockReset();
  document.body.innerHTML = '<div id="app"></div>';
  const { renderLogin } = await import("./login");
  renderLogin(document.querySelector<HTMLDivElement>("#app")!, onSuccess);
}

async function abrirWeb(ruta = "/"): Promise<void> {
  vi.resetModules();
  vi.stubEnv("MODE", "web"); // `vite build --mode web`
  vi.doMock("@tauri-apps/api/core", () => import("../web-transport/index"));
  history.replaceState(null, "", ruta);
  await pintarLogin();
}

async function abrirEscritorio(): Promise<void> {
  vi.resetModules();
  vi.stubEnv("MODE", "production");
  vi.doMock("@tauri-apps/api/core", () => ({ invoke: nativo }));
  history.replaceState(null, "", "/");
  await pintarLogin();
}

/** El navegador con las cookies bloqueadas: tocar el almacenamiento lanza error. */
function bloquearAlmacenamiento(): void {
  for (const nombre of ["localStorage", "sessionStorage"] as const) {
    vi.spyOn(window, nombre, "get").mockImplementation(() => {
      throw new DOMException("Access is denied for this document.", "SecurityError");
    });
  }
}

const campo = (id: string) => document.querySelector<HTMLInputElement>(`#${id}`)!;
const enviar = (id: string) =>
  document.querySelector(`#${id}`)!.dispatchEvent(new Event("submit", { bubbles: true, cancelable: true }));

/** Entra con una cuenta inventada y devuelve el servidor que recibe la app. */
async function entrar(): Promise<string> {
  if (!campo("f-tenant").value) campo("f-tenant").value = "puesto-inventado";
  campo("f-email").value ||= "rosa@ejemplo.cl";
  campo("f-password").value = "clave-inventada";
  enviar("login-form");
  await vi.waitFor(() => expect(onSuccess).toHaveBeenCalled());
  return onSuccess.mock.calls[0][1] as string;
}

const pedidos = () => fetchMock.mock.calls.map((c) => new URL(String(c[0]), location.href));
const origenes = () => [...new Set(pedidos().map((u) => u.origin))];
const rutas = () => pedidos().map((u) => u.pathname);

beforeEach(() => {
  localStorage.clear();
  sessionStorage.clear();
  necesitaCuenta = false;
  fetchMock.mockReset().mockImplementation(servidorFalso);
  nativo.mockReset().mockImplementation(puenteFalso);
  vi.stubGlobal("fetch", fetchMock);
  vi.stubEnv("VITE_DEFAULT_SERVER_URL", PROPIO);
});

afterEach(() => {
  vi.restoreAllMocks();
  vi.doUnmock("@tauri-apps/api/core");
  vi.unstubAllGlobals();
  vi.unstubAllEnvs();
});

describe("la web usa solo su propio servidor", () => {
  it("sin parámetros, entra al de siempre", async () => {
    await abrirWeb();
    expect(await entrar()).toBe(PROPIO);
    expect(rutas()).toContain("/api/v1/login");
    expect(origenes()).toEqual([PROPIO]);
  });

  it("con `?server=` de otro lado, entrar va al de siempre", async () => {
    await abrirWeb(`/?server=${encodeURIComponent(OTRO)}`);
    expect(await entrar()).toBe(PROPIO);
    expect(rutas()).toContain("/api/v1/login");
    expect(origenes()).toEqual([PROPIO]);
    expect(localStorage.getItem(GUARDADO)).toBe(PROPIO);
  });

  it("con `?server=` de otro lado, crear la cuenta va al de siempre", async () => {
    necesitaCuenta = true;
    await abrirWeb(`/?server=${encodeURIComponent(OTRO)}`);
    await vi.waitFor(() => expect(campo("s-name")).not.toBeNull());
    campo("s-name").value = "Puesto Inventado";
    campo("s-email").value = "rosa@ejemplo.cl";
    campo("s-password").value = "clave-inventada";
    enviar("setup-form");
    await vi.waitFor(() => expect(onSuccess).toHaveBeenCalled());
    expect(onSuccess.mock.calls[0][1]).toBe(PROPIO);
    expect(rutas()).toContain("/api/v1/setup");
    expect(origenes()).toEqual([PROPIO]);
  });

  it("`?tenant=` y `?email=` siguen llenando sus campos", async () => {
    await abrirWeb("/?tenant=feria-sur&email=ana%40ejemplo.cl");
    expect(campo("f-tenant").value).toBe("feria-sur");
    expect(campo("f-email").value).toBe("ana@ejemplo.cl");
    await entrar();
    const login = fetchMock.mock.calls.find((c) => String(c[0]).endsWith("/api/v1/login"))!;
    expect(JSON.parse(login[1].body)).toMatchObject({ tenant: "feria-sur", email: "ana@ejemplo.cl" });
  });

  it("no muestra dónde escribir otro servidor, ni al entrar ni al crear la cuenta", async () => {
    await abrirWeb();
    expect(campo("f-email")).not.toBeNull();
    expect(campo("f-server")).toBeNull();
    expect(document.querySelector("#adv-conn")).toBeNull();

    necesitaCuenta = true;
    await abrirWeb();
    await vi.waitFor(() => expect(campo("s-email")).not.toBeNull());
    expect(campo("s-server")).toBeNull();
    expect(document.querySelector("#s-adv-conn")).toBeNull();
  });

  it("si otra pestaña guarda otro servidor, cerrar sesión y entrar va al de siempre", async () => {
    await abrirWeb();
    await entrar();
    localStorage.setItem(GUARDADO, OTRO);
    fetchMock.mockClear();
    await pintarLogin(); // «Cerrar sesión» dibuja el ingreso sin recargar
    expect(await entrar()).toBe(PROPIO);
    expect(rutas()).toContain("/api/v1/login");
    expect(origenes()).toEqual([PROPIO]);
  });

  it("si se puede leer lo guardado pero no escribir, entra al de siempre", async () => {
    localStorage.setItem(GUARDADO, OTRO);
    const real = window.localStorage;
    vi.spyOn(window, "localStorage", "get").mockReturnValue({
      getItem: (k: string) => real.getItem(k),
      setItem: () => {
        throw new DOMException("lleno", "QuotaExceededError");
      },
    } as unknown as Storage);
    await abrirWeb();
    expect(localStorage.getItem(GUARDADO)).toBe(OTRO);
    expect(await entrar()).toBe(PROPIO);
    expect(origenes()).toEqual([PROPIO]);
  });

  it("con otro servidor ya guardado, abrir y entrar va al de siempre", async () => {
    localStorage.setItem(GUARDADO, OTRO);
    await abrirWeb();
    expect(await entrar()).toBe(PROPIO);
    expect(rutas()).toContain("/api/v1/login");
    expect(origenes()).toEqual([PROPIO]);
    expect(localStorage.getItem(GUARDADO)).toBe(PROPIO);
  });

  it("con el almacenamiento bloqueado, entra al de siempre", async () => {
    bloquearAlmacenamiento();
    await abrirWeb(`/?server=${encodeURIComponent(OTRO)}`);
    expect(await entrar()).toBe(PROPIO);
    expect(rutas()).toContain("/api/v1/login");
    expect(origenes()).toEqual([PROPIO]);
  });

  it("sin servidor puesto al compilar, bloqueado o no, entra al mismo", async () => {
    vi.stubEnv("VITE_DEFAULT_SERVER_URL", undefined);
    await abrirWeb();
    const normal = await entrar();
    bloquearAlmacenamiento();
    await abrirWeb();
    expect(await entrar()).toBe(normal);
  });
});

describe("el programa de escritorio elige y recuerda su servidor", () => {
  it("entra al que se escribió y lo propone al volver a abrir", async () => {
    const local = "http://192.168.1.50:8080";
    await abrirEscritorio();
    campo("f-server").value = local;
    expect(await entrar()).toBe(local);

    nativo.mockClear();
    await abrirEscritorio();
    expect(campo("f-server").value).toBe(local);
    expect(await entrar()).toBe(local);
    expect(nativo).toHaveBeenCalledWith("login", expect.objectContaining({ serverUrl: local }));
    expect(fetchMock).not.toHaveBeenCalled();
  });

  it("sin nada guardado ni almacenamiento, propone este mismo equipo", async () => {
    bloquearAlmacenamiento();
    await abrirEscritorio();
    expect(campo("f-server").value).toBe("http://127.0.0.1:8080");
  });
});
