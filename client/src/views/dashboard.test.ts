import { describe, expect, it } from "vitest";

import { expiryTile, todayLine } from "./dashboard";

const lot = (stock: number) =>
  ({ product_id: "product:1", name: "Palta", batch_number: null, expiry_date: "2027-01-05", stock }) as never;

describe("ficha «Por vencer» del Panel", () => {
  it("cuenta los lotes con stock del reporte de vencimientos", () => {
    const html = expiryTile({ ok: true, value: [lot(600), lot(76), lot(0)] });
    expect(html).toMatch(/>\s*2\s*</);
    expect(html).toContain("lotes vencidos o a 30 días");
  });

  it("no muestra un cero cuando el reporte falla", () => {
    const html = expiryTile({ ok: false, reason: "sin conexión" });
    expect(html).toContain("—");
    expect(html).toContain("sin conexión");
  });
});

describe("fecha del Panel", () => {
  it("va en minúsculas y sin coma", () => {
    expect(todayLine(new Date(2026, 11, 28, 12))).toBe("Resumen de hoy · lunes 28 de diciembre");
  });
});
