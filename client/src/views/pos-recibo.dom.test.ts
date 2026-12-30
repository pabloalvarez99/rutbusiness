// @vitest-environment happy-dom
//
// El comprobante del POS ofrece firmar la boleta, así que tiene que decir ahí
// mismo que el envío al SII no está disponible.
import { describe, it, expect, vi } from "vitest";

vi.mock("../api", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../api")>()),
  listProducts: vi.fn(async () => [
    { id: "product:tomate", name: "Tomate", price: "2000", stock: 50, active: true },
  ]),
  listProductVariants: vi.fn(async () => []),
  posSale: vi.fn(async () => ({ orderId: "order:1", loyaltyPointsAwarded: 0, lowStockAlerts: [] })),
  getReceipt: vi.fn(async () => ({
    order_id: "order:1",
    folio_or_number: "1",
    datetime: "2026-01-01T12:00:00Z",
    tenant_name: "Puesto de prueba",
    items: [{ name: "Tomate", qty: 1, unit_price: "2000", line_total: "2000" }],
    subtotal: "2000",
    discount: "0",
    total: "2000",
    payment_method: "pos_cash",
    cash_amount: "2000",
    card_amount: null,
    change: "0",
    loyalty_points_awarded: 0,
    cashier: null,
    footer_note: "",
  })),
  sucursalParaVenta: () => undefined,
}));
vi.mock("../vertical", async (importOriginal) => {
  const real = await importOriginal<typeof import("../vertical")>();
  return {
    ...real,
    loadFeatures: vi.fn(async () => real.featuresForRubro("minimarket")),
    loadBusinessName: vi.fn(async () => "Puesto de prueba"),
  };
});

import { renderPos } from "./pos";
import { SII_UNAVAILABLE } from "./sii";

describe("comprobante del POS", () => {
  it("dice que el envío al SII todavía no está disponible", async () => {
    document.body.innerHTML = `<div id="h"></div>`;
    const host = document.querySelector<HTMLElement>("#h")!;
    const $ = (sel: string) => host.querySelector<HTMLElement>(sel)!;
    renderPos(host, "http://prueba.invalid");
    await vi.waitFor(() => expect($(".pos-result")).not.toBeNull());
    $(".pos-result").click();
    await vi.waitFor(() => expect($(".pos-line")).not.toBeNull());
    $('[data-method="pos_debit"]').click();
    $("#pos-charge").click();

    await vi.waitFor(() => expect($("#rcpt-sii")).not.toBeNull());
    expect($("#rcpt-sii").textContent).toContain(SII_UNAVAILABLE);
    expect($("#receipt-print").textContent).not.toMatch(/Enviar (al )?SII|Consultar/);
  });
});
