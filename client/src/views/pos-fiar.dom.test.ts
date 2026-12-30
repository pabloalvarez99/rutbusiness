// @vitest-environment happy-dom
//
// Fiar tocando, contra el renderPos real (solo `../api` simulado):
//  · «Cobrar» sigue al cliente elegido: elegirlo lo activa, quitarlo lo apaga.
//  · Lo fiado viaja sin `cash` ni `card`: el reporte del día suma `card` como
//    «Tarjeta», y una deuda no es un cobro con tarjeta.
//  · Con una venta en camino, cambiar cliente o medio de pago no reactiva
//    «Cobrar», y el carrito enviado no se guarda, no se cambia ni se reemplaza.
import { describe, it, expect, vi, beforeEach } from "vitest";

const api = vi.hoisted(() => ({
  posSale: vi.fn(),
  customerSearch: vi.fn(),
  listProducts: vi.fn(),
}));

vi.mock("../api", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../api")>()),
  ...api,
  listProductVariants: vi.fn(async () => []),
  getReceipt: vi.fn(async () => {
    throw new Error("sin boleta en la prueba");
  }),
  sucursalParaVenta: () => undefined,
}));
vi.mock("../vertical", async (importOriginal) => {
  const real = await importOriginal<typeof import("../vertical")>();
  return {
    ...real,
    loadFeatures: vi.fn(async () => real.featuresForRubro("feria")),
    loadBusinessName: vi.fn(async () => "Puesto de prueba"),
  };
});

import { renderPos } from "./pos";

const CLIENTA = { id: "customer:prueba", name: "Persona Inventada", rut: null, loyalty_points: 0 };
const PRODUCTO = { id: "product:tomate", name: "Tomate", price: "2000", stock: 50, active: true };

let host: HTMLElement;
const $ = <T extends HTMLElement>(sel: string): T => host.querySelector<T>(sel)!;
const cobrar = (): HTMLButtonElement => $<HTMLButtonElement>("#pos-charge");
const medio = (id: string): void => $(`[data-method="${id}"]`).click();
const quitarCliente = (): void => $(".customer-chip-x").click();

async function agregarProducto(): Promise<void> {
  await vi.waitFor(() => expect($(".pos-result")).not.toBeNull());
  $(".pos-result").click();
  await vi.waitFor(() => expect($(".pos-line")).not.toBeNull());
}

async function elegirCliente(): Promise<void> {
  const buscar = $<HTMLInputElement>("#pos-cust-search");
  buscar.value = "Persona";
  buscar.dispatchEvent(new Event("input", { bubbles: true }));
  await vi.waitFor(() => expect($(".pos-cust-result")).not.toBeNull());
  $(".pos-cust-result").click();
}

/** Argumentos de la única venta enviada, con nombre. */
function ventaEnviada() {
  expect(api.posSale).toHaveBeenCalledTimes(1);
  const [, items, method, cash, card, customer] = api.posSale.mock.calls[0];
  return { items, method, cash, card, customer };
}

beforeEach(async () => {
  vi.clearAllMocks();
  api.listProducts.mockResolvedValue([PRODUCTO]);
  api.customerSearch.mockResolvedValue([CLIENTA]);
  api.posSale.mockResolvedValue({ orderId: "", loyaltyPointsAwarded: 0, lowStockAlerts: [] });
  document.body.innerHTML = `<div id="h"></div>`;
  host = document.querySelector<HTMLElement>("#h")!;
  renderPos(host, "http://prueba.invalid");
  await agregarProducto();
});

describe("fiar tocando", () => {
  it("elegir a la persona activa «Cobrar» y quitarla lo apaga", async () => {
    medio("pos_fiado");
    expect(cobrar().disabled).toBe(true);

    await elegirCliente();
    expect(cobrar().disabled).toBe(false);

    quitarCliente();
    expect(cobrar().disabled).toBe(true);
  });

  it("cobrar manda pos_fiado con el cliente, sin cash ni card", async () => {
    // Cliente primero y «Fiar» después: este orden ya activaba «Cobrar», así
    // el caso mide solo lo que se envía.
    await elegirCliente();
    medio("pos_fiado");
    cobrar().click();

    const v = ventaEnviada();
    expect(v.method).toBe("pos_fiado");
    expect(v.customer).toBe(CLIENTA.id);
    expect(v.items).toHaveLength(1);
    expect(v.cash).toBeUndefined();
    expect(v.card).toBeUndefined();
  });

  it("recuperar una venta en espera con su cliente deja fiar", async () => {
    medio("pos_fiado");
    await elegirCliente();
    $("#pos-hold").click();
    expect(cobrar().disabled).toBe(true);

    $(".pos-held-chip").click();
    expect(cobrar().disabled).toBe(false);
  });
});

describe("los otros medios de pago mandan lo mismo de siempre", () => {
  it.each([
    ["pos_cash", "2000", undefined],
    ["pos_debit", undefined, "2000"],
    ["pos_credit", undefined, "2000"],
    ["pos_transferencia", undefined, undefined],
  ])("%s → cash %s, card %s", (id, cash, card) => {
    medio(id);
    cobrar().click();
    expect(ventaEnviada()).toMatchObject({ method: id, cash, card });
  });
});

describe("con una venta en camino", () => {
  it("cambiar el medio de pago o quitar al cliente no reactiva «Cobrar»", async () => {
    let responder!: (v: unknown) => void;
    api.posSale.mockReturnValue(new Promise((r) => (responder = r)));
    await elegirCliente();
    cobrar().click();
    expect(cobrar().disabled).toBe(true);

    quitarCliente();
    expect(cobrar().disabled).toBe(true);
    medio("pos_debit");
    expect(cobrar().disabled).toBe(true);
    cobrar().click();
    expect(api.posSale).toHaveBeenCalledTimes(1);

    // Al responder el servidor, la venta siguiente se puede cobrar.
    responder({ orderId: "", loyaltyPointsAwarded: 0, lowStockAlerts: [] });
    await vi.waitFor(() => expect($(".pos-line")).toBeNull());
    await agregarProducto();
    expect(cobrar().disabled).toBe(false);
  });

  const f2 = (): void => {
    host.dispatchEvent(new KeyboardEvent("keydown", { key: "F2", bubbles: true, cancelable: true }));
  };

  it("no se puede dejar en espera, así que no se fía dos veces", async () => {
    let responder!: (v: unknown) => void;
    api.posSale.mockReturnValue(new Promise((r) => (responder = r)));
    medio("pos_fiado");
    await elegirCliente();
    cobrar().click();

    expect($<HTMLButtonElement>("#pos-hold").disabled).toBe(true);
    f2();
    expect($(".pos-held-chip")).toBeNull();
    expect($("#pos-error").textContent).toContain("Espera un momento");

    responder({ orderId: "", loyaltyPointsAwarded: 0, lowStockAlerts: [] });
    await vi.waitFor(() => expect($(".pos-line")).toBeNull());
    expect($(".pos-held-chip")).toBeNull();
    expect($("#pos-error").hidden).toBe(true);
    expect(api.posSale).toHaveBeenCalledTimes(1);
  });

  it("recuperar otra venta espera a que termine, y no la pierde", async () => {
    $('.qty-btn[data-act="inc"]').click();
    $("#pos-hold").click(); // la primera, de 2, queda en espera; se cobra otra de 1
    await agregarProducto();
    let responder!: (v: unknown) => void;
    api.posSale.mockReturnValue(new Promise((r) => (responder = r)));
    cobrar().click();
    $(".pos-held-chip").click();
    expect(host.querySelectorAll(".pos-held-chip")).toHaveLength(1);

    responder({ orderId: "", loyaltyPointsAwarded: 0, lowStockAlerts: [] });
    await vi.waitFor(() => expect($(".pos-line")).toBeNull());
    $(".pos-held-chip").click();
    expect($(".qty-val").textContent).toBe("2");
    expect($(".pos-held-chip")).toBeNull();
  });

  it("agregar, sumar o quitar productos no cambia lo enviado", async () => {
    api.posSale.mockReturnValue(new Promise(() => {}));
    cobrar().click();
    const cantidad = () => $(".qty-val").textContent;

    $(".pos-result").click();
    await vi.waitFor(() => expect($("#pos-error").hidden).toBe(false));
    $('.qty-btn[data-act="inc"]').click();
    expect(cantidad()).toBe("1");
    $('.qty-btn[data-act="dec"]').click();
    $(".pos-line").dispatchEvent(new KeyboardEvent("keydown", { key: "Delete", bubbles: true }));
    expect(cantidad()).toBe("1");
  });

  it("si la venta falla, el carrito sigue y se puede dejar en espera", async () => {
    api.posSale.mockRejectedValue("falla de prueba");
    cobrar().click();
    await vi.waitFor(() => expect($<HTMLButtonElement>("#pos-hold").disabled).toBe(false));
    expect($(".pos-line")).not.toBeNull();
  });

  it("si la venta falla, «Cobrar» vuelve a quedar activo", async () => {
    api.posSale.mockRejectedValue("falla de prueba");
    cobrar().click();
    await vi.waitFor(() => expect($("#pos-error").hidden).toBe(false));
    await vi.waitFor(() => expect(cobrar().disabled).toBe(false));
  });
});
