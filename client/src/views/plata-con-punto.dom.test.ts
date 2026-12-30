// @vitest-environment happy-dom
//
// En Chile el punto separa miles: «2.000» son dos mil pesos. Una sola tabla
// recorre TODOS los campos de plata que se escriben a mano (menos los del POS,
// que tienen sus pruebas): monta la vista real, escribe el texto, aprieta el
// botón y mira qué se le manda al servidor. Solo se simula `invoke`, el borde.
//
// Hay dos reglas. Un MONTO (caja, gasto, pago, abono, precio de venta) va en la
// moneda del negocio: en pesos no hay centavos y «2.50» se pregunta, no se
// recorta. Un PRECIO POR UNIDAD (costo, precio de factura) sí lleva decimales.
import { describe, it, expect, vi, beforeEach } from "vitest";

const invoke = vi.hoisted(() => vi.fn());
vi.mock("@tauri-apps/api/core", () => ({ invoke }));

import { renderCaja } from "./caja";
import { renderGastos } from "./gastos";
import { renderCompras } from "./compras";
import { renderInventory } from "./inventory";
import { renderFacturas } from "./facturas";
import { renderClientes } from "./clientes";
import { loadRubroPack } from "../vertical";

const SRV = "http://localhost:8080";
type Args = Record<string, any>;

const SESION = {
  id: "cash_register_session:1", user: "user:1", register_name: "caja-1",
  opening_cash: "2000", opening_notes: null, status: "open", opened_at: "2026-12-22T12:00:00Z",
};
const OC = {
  id: "purchase_order:1", supplier: "supplier:1", currency: "CLP", status: "sent",
  total: "5000", external_ref: null, notes: null, created_at: "2026-12-22T12:00:00Z", items: [],
};
const CLIENTE = {
  id: "customer:1", name: "Clienta Inventada", rut: null, phone: null, email: null, loyalty_points: 0,
  active: true, created_at: "2026-12-22T12:00:00Z", updated_at: "2026-12-22T12:00:00Z",
  total_spent: "0", visit_count: 0,
};
const PRODUCTO = { id: "product:1", name: "Tomate", price: "1000", cost_price: null, stock: 5, active: true };

/** Lo que responde el servidor simulado; cada prueba puede pisar una respuesta. */
let respuestas: Record<string, unknown>;

beforeEach(async () => {
  document.body.innerHTML = "";
  localStorage.clear();
  respuestas = {
    cash_sessions: [],
    open_cash_session: SESION,
    cash_arqueo: { session: SESION, cash_sales: "0", movements_in: "0", movements_out: "0" },
    close_cash_session: { session: { ...SESION, status: "closed", discrepancia: "0" } },
    list_expenses: [],
    list_purchase_orders: [OC],
    list_suppliers: [{ id: "supplier:1", name: "Vega", active: true }],
    get_purchase_order: OC,
    get_po_payments: { total: "5000", paid: "0", balance: "5000", fully_paid: false, payments: [] },
    inventory_summary: { total: 1, active: 1, low_stock: 0, out_of_stock: 0, inventory_value: "0" },
    list_products: [PRODUCTO],
    product_detail: PRODUCTO,
    list_product_variants: [],
    list_batches: [],
    dte_caf_status: { cafs: [], folios_restantes: 0 },
    list_dtes: [],
    emit_documento: { tipo: 33, folio: 1 },
    rubro_pack: {
      rubro: "farmacia",
      features: { recetas: true, lotes: true, physical_stock: true, clinical: true },
      vocab: { item: "Producto", catalog: "Inventario" },
      attrs: [],
    },
    create_product: PRODUCTO,
    create_product_variant: { ...PRODUCTO, id: "product:2" },
    customer_search: [CLIENTE],
    customer_detail: CLIENTE,
    customer_history: [],
    customer_account: {
      customer: CLIENTE.id, balance: "5000", total_charged: "5000", total_paid: "0", entries: [],
    },
    get_setting: null, // sin `money.currency` = CLP
  };
  invoke.mockReset();
  invoke.mockImplementation(async (cmd: string) => {
    const r = cmd in respuestas ? respuestas[cmd] : [];
    return typeof r === "function" ? r() : r; // una función puede fallar como falla la red
  });
  await loadRubroPack(SRV); // el rubro queda en memoria entre pruebas
});

const el = <T extends HTMLElement = HTMLInputElement>(sel: string) =>
  vi.waitFor(() => {
    const found = document.querySelector<T>(sel);
    if (!found) throw new Error(`no apareció ${sel}`);
    return found;
  }, { interval: 2 });
const click = async (sel: string) => (await el<HTMLElement>(sel)).click();
const escribir = async (sel: string, texto: string) => {
  const input = await el(sel);
  input.value = texto;
  input.dispatchEvent(new Event("input", { bubbles: true }));
};
const montar = (render: (h: HTMLElement, s: string) => void) => {
  const host = document.createElement("div");
  document.body.appendChild(host);
  render(host, SRV);
};

interface Campo {
  nombre: string;
  /** Precio por unidad: la coma es decimal. Los demás son montos. */
  porUnidad?: boolean;
  /** Cuántos decimales acepta un precio por unidad (Facturas no tiene tope). */
  sinTope?: boolean;
  input: string;
  boton: string;
  error: string;
  cmd: string;
  abrir: () => Promise<void>;
  leer: (a: Args) => string;
  /** Vacío no es un error acá: el dato es opcional. */
  opcional?: boolean;
  /** Cero es una respuesta válida (caja sin sencillo, costo de regalo). */
  aceptaCero?: boolean;
}

const abrirAlta = async () => {
  montar(renderInventory);
  await click("#inv-new-btn");
  await escribir("#np-name", "Tomate");
};
const abrirVariante = async () => {
  montar(renderInventory);
  await click("tr[data-id]");
  await click("#pd-add-variant");
  await escribir("#vf-barcode", "SKU-001");
};
const FERIA = {
  rubro: "feria",
  features: { recetas: false, lotes: false, physical_stock: true, clinical: false },
  vocab: { item: "Producto", catalog: "Inventario" },
  attrs: [
    { key: "unidad", label: "Se vende por", kind: "text" },
    { key: "precio_ref", label: "Precio de referencia", kind: "money" },
  ],
};

const CAMPOS: Campo[] = [
  {
    nombre: "caja · monto inicial",
    input: "#caja-amount", boton: "#caja-confirm", error: "#caja-modal-error",
    cmd: "open_cash_session", leer: (a) => a.openingCash, aceptaCero: true,
    abrir: async () => {
      montar(renderCaja);
      await click("#caja-body #caja-open-btn");
    },
  },
  {
    nombre: "caja · efectivo contado",
    input: "#caja-counted", boton: "#caja-confirm", error: "#caja-modal-error",
    cmd: "close_cash_session", leer: (a) => a.closingCashCounted, aceptaCero: true,
    abrir: async () => {
      respuestas.cash_sessions = [SESION];
      montar(renderCaja);
      await click(".caja-close-one");
      await el(".arqueo-total");
    },
  },
  {
    nombre: "gastos · monto",
    input: "#gasto-amount", boton: "#gasto-confirm", error: "#gasto-modal-error",
    cmd: "create_expense", leer: (a) => a.amount,
    abrir: async () => {
      montar(renderGastos);
      await click("#gastos-new-btn");
      await escribir("#gasto-description", "Flete");
    },
  },
  {
    nombre: "compras · costo unitario", porUnidad: true,
    input: ".po-l-cost", boton: "#po-c-save", error: "#po-c-error",
    cmd: "create_purchase_order", leer: (a) => a.items[0].unit_cost, aceptaCero: true,
    abrir: async () => {
      montar(renderCompras);
      await click("#po-new");
      await escribir(".po-l-name", "Tomate");
    },
  },
  {
    nombre: "compras · pago al proveedor",
    input: "#po-ap-amount", boton: "#po-ap-confirm", error: "#po-ap-error",
    cmd: "create_po_payment", leer: (a) => a.amount,
    abrir: async () => {
      montar(renderCompras);
      await click(".po-row");
      await click("#po-ap-pay");
    },
  },
  {
    nombre: "inventario · costo del lote", porUnidad: true,
    input: "#lf-cost", boton: "#lf-confirm", error: "#lf-error",
    cmd: "create_batch", leer: (a) => a.cost, opcional: true, aceptaCero: true,
    abrir: async () => {
      montar(renderInventory);
      await click("tr[data-id]");
      await click("#pd-add-lote");
      await escribir("#lf-code", "L-1");
      await escribir("#lf-expiry", "2027-06-01");
    },
  },
  {
    nombre: "facturas · precio unitario", porUnidad: true, sinTope: true,
    input: 'input[data-f="precio"]', boton: "#fac-emit-btn", error: "#fac-emit-status",
    cmd: "emit_documento", leer: (a) => a.items[0].precio_unitario, aceptaCero: true,
    abrir: async () => {
      montar(renderFacturas);
      await escribir("#fac-rut", "76123456-0");
      for (const id of ["rs", "giro", "dir", "comuna", "pass"]) await escribir(`#fac-${id}`, "x");
      await escribir('input[data-f="nombre"]', "Tomate");
    },
  },
  {
    nombre: "alta · precio de venta",
    input: "#np-price", boton: "#np-confirm", error: "#np-error",
    cmd: "create_product", leer: (a) => a.price, aceptaCero: true, abrir: abrirAlta,
  },
  {
    nombre: "alta · costo", porUnidad: true,
    input: "#np-cost", boton: "#np-confirm", error: "#np-error",
    cmd: "create_product", leer: (a) => a.costPrice, opcional: true, aceptaCero: true,
    abrir: async () => {
      await abrirAlta();
      await escribir("#np-price", "1000");
    },
  },
  {
    nombre: "alta · precio de referencia",
    input: "#np-attr-precio_ref", boton: "#np-confirm", error: "#np-error",
    cmd: "create_product", leer: (a) => a.attrs?.precio_ref, opcional: true, aceptaCero: true,
    abrir: async () => {
      respuestas.rubro_pack = FERIA;
      await loadRubroPack(SRV);
      await abrirAlta();
      await escribir("#np-price", "1000");
    },
  },
  {
    nombre: "variante · precio",
    input: "#vf-price", boton: "#vf-confirm", error: "#vf-error",
    cmd: "create_product_variant", leer: (a) => a.price, opcional: true, aceptaCero: true,
    abrir: abrirVariante,
  },
  {
    nombre: "variante · costo", porUnidad: true,
    input: "#vf-cost", boton: "#vf-confirm", error: "#vf-error",
    cmd: "create_product_variant", leer: (a) => a.costPrice, opcional: true, aceptaCero: true,
    abrir: abrirVariante,
  },
  {
    nombre: "variante · precio de referencia",
    input: "#vf-attr-precio_ref", boton: "#vf-confirm", error: "#vf-error",
    cmd: "create_product_variant", leer: (a) => a.attrs?.precio_ref, opcional: true, aceptaCero: true,
    abrir: async () => {
      respuestas.rubro_pack = FERIA;
      await loadRubroPack(SRV);
      await abrirVariante();
    },
  },
  {
    nombre: "clientes · abono",
    input: "#cli-abono", boton: '.cli-abono-form button[type="submit"]', error: ".cli-abono-msg",
    cmd: "record_abono", leer: (a) => a.amount,
    abrir: async () => {
      montar(renderClientes);
      await escribir("#cli-search", "Clienta");
      await click(".cli-result");
    },
  },
];
const MONTOS = CAMPOS.filter((c) => !c.porUnidad);
const POR_UNIDAD = CAMPOS.filter((c) => c.porUnidad);

const llamadas = (cmd: string): Args[] =>
  invoke.mock.calls.filter(([c]) => c === cmd).map(([, a]) => a as Args);

/** Escribe `texto` en el campo, confirma y devuelve lo que salió al servidor. */
async function manda(c: Campo, texto: string): Promise<string> {
  await c.abrir();
  await escribir(c.input, texto);
  await click(c.boton);
  return vi.waitFor(() => {
    const [a] = llamadas(c.cmd);
    if (!a) {
      throw new Error(`no se mandó ${c.cmd}: ${document.querySelector(c.error)?.textContent}`);
    }
    return c.leer(a);
  }, { timeout: 400, interval: 2 });
}

/** Escribe `texto`, confirma y exige que NO salga nada. Devuelve el aviso. */
async function rechaza(c: Campo, texto: string): Promise<string> {
  await c.abrir();
  await escribir(c.input, texto);
  const boton = await el<HTMLButtonElement>(c.boton);
  boton.click();
  await new Promise((r) => setTimeout(r, 20));
  expect(llamadas(c.cmd)).toEqual([]);
  // Vacío: «cerrar caja» no deja apretar y el abono lo frena el navegador (`required`).
  if (texto === "" && (boton.disabled || (await el(c.input)).required)) return "falta el monto";
  expect(boton.disabled).toBe(false); // se puede corregir y volver a apretar
  const err = document.querySelector<HTMLElement>(c.error)!;
  expect(err.hidden).toBe(false);
  return err.textContent!;
}

const casos = (textos: string[], campos = CAMPOS) =>
  campos.flatMap((c) => textos.map((t) => [c.nombre, t, c] as const));
const enDolares = () => {
  respuestas.get_setting = { key: "money.currency", value: "USD", updated_at: "" };
};

describe("campos de plata: lo que se escribe es lo que se guarda", () => {
  it.each(casos(["2.000", "$2.000", "2000", "$ 2.000"]))("%s: «%s» manda 2000", async (_n, t, c) => {
    expect(await manda(c, t)).toBe("2000");
  });

  it.each(casos(["1500.00", "1.500,00"]))("%s: «%s» manda 1500, no 150000", async (_n, t, c) => {
    expect(await manda(c, t)).toBe("1500");
  });

  it.each(casos(["abc", "-500", "2.00.0", "", "0"]))(
    "%s: «%s» no se guarda y la pantalla dice por qué",
    async (_n, t, c) => {
      if (t === "0" && c.aceptaCero) return expect(await manda(c, t)).toBe("0");
      if (t === "" && c.opcional) return expect(await manda(c, t)).toBeUndefined();
      expect(await rechaza(c, t)).toMatch(/monto|efectivo|costo|precio/i);
    },
  );
});

describe("montos en una moneda sin centavos", () => {
  it.each(
    [["2.50", "2.500"], ["2,50", "2.500"], ["12.5", "12.500"], ["2.00", "2.000"], ["12,345", "12.345"]].flatMap(
      ([t, sugerido]) => MONTOS.map((c) => [c.nombre, t, sugerido, c] as const),
    ),
  )("%s: «%s» no se guarda y pregunta si era %s", async (_n, t, sugerido, c) => {
    expect(await rechaza(c, t)).toContain(`¿Quisiste decir ${sugerido}?`);
  });

  // «1000.50» puede ser un 1.000.500 a medio escribir: no se bota nada en silencio.
  it.each(casos(["1500.50", "1.500,50", "1500.99", "12500.9", "1000.5"], MONTOS))(
    "%s: «%s» trae centavos de verdad y no se guarda",
    async (_n, t, c) => {
      expect(await rechaza(c, t)).toMatch(/no lleva centavos/);
    },
  );

  // Le falta un cero o le sobra un punto: no se adivina.
  it.each(casos(["1.500.00", "1,500.00", "0.50"], MONTOS))("%s: «%s» no se guarda", async (_n, t, c) => {
    await rechaza(c, t);
  });
});

describe("moneda con centavos (el servidor acepta money.currency = USD)", () => {
  it.each(casos(["12.50", "12,50"]))("%s: «%s» manda 12.5", async (_n, t, c) => {
    enDolares();
    expect(await manda(c, t)).toBe("12.5");
  });

  it.each(casos(["2.000"]))("%s: «%s» sigue siendo dos mil", async (_n, t, c) => {
    enDolares();
    expect(await manda(c, t)).toBe("2000");
  });
});

// El navegador dice que COP tiene 0 decimales; el servidor (money.rs) guarda 2.
it.each([
  ["COP", "1500.5"],
  [" usd ", "1500.5"], // el servidor también perdona espacios y minúsculas
])("los decimales de la moneda son los del servidor: «%s»", async (moneda, sale) => {
  respuestas.get_setting = { key: "money.currency", value: moneda, updated_at: "" };
  expect(await manda(CAMPOS.find((c) => c.cmd === "create_expense")!, "1500.50")).toBe(sale);
});

describe("precio por unidad: la coma es decimal, el punto con tres dígitos es miles", () => {
  it.each(
    [
      ["12,345", "12.345"],
      ["833,3333", "833.3333"],
      ["833.3333", "833.3333"],
      ["2.50", "2.5"],
      ["0,5", "0.5"],
      ["12.345", "12345"],
      ["1.234.567,89", "1234567.89"],
      // Más dígitos de los que aguanta un number: viaja como texto.
      ["12345678901234567,1234", "12345678901234567.1234"],
    ].flatMap(([t, sale]) => POR_UNIDAD.map((c) => [c.nombre, t, sale, c] as const)),
  )("%s: «%s» manda %s", async (_n, t, sale, c) => {
    expect(await manda(c, t)).toBe(sale);
  });

  it.each(casos(["1500.125", "0.125"], POR_UNIDAD))(
    "%s: «%s» no se sabe si es miles o decimal, y se pregunta",
    async (_n, t, c) => {
      expect(await rechaza(c, t)).toContain(`¿Quisiste decir ${t.replace(".", ",")}?`);
    },
  );

  it.each(POR_UNIDAD.map((c) => [c.nombre, c] as const))("%s: cinco decimales", async (_n, c) => {
    if (c.sinTope) expect(await manda(c, "12,34567")).toBe("12.34567");
    else expect(await rechaza(c, "12,34567")).toMatch(/hasta 4 decimales/);
  });
});

describe("pago al proveedor: el saldo que viene del servidor", () => {
  const pago = CAMPOS.find((c) => c.cmd === "create_po_payment")!;
  it.each([
    ["1500.00", 1500],
    ["1500", 1500],
    ["1500.50", 1500.5],
    ["2.000", 2], // Decimal con 3 decimales: acá el punto NO es de miles
  ])("saldo «%s» sin tocar paga %d", async (balance, esperado) => {
    respuestas.get_po_payments = { total: balance, paid: "0", balance, fully_paid: false, payments: [] };
    await pago.abrir();
    await click(pago.boton);
    await vi.waitFor(() => expect(llamadas(pago.cmd)).toHaveLength(1));
    expect(Number(pago.leer(llamadas(pago.cmd)[0]))).toBe(esperado);
  });

  it.each([
    ["1500.00", "CLP", "1500"],
    ["1500.50", "CLP", "1501"], // lo mismo que muestra «Saldo $1.501»
    ["12.50", "USD", "12.50"],
  ])("saldo «%s» en %s llena el campo con «%s»", async (balance, moneda, campo) => {
    if (moneda === "USD") enDolares();
    respuestas.get_po_payments = { total: balance, paid: "0", balance, fully_paid: false, payments: [] };
    await pago.abrir();
    expect((await el(pago.input)).value).toBe(campo);
    await click(pago.boton);
    await vi.waitFor(() => expect(llamadas(pago.cmd)).toHaveLength(1));
    expect(pago.leer(llamadas(pago.cmd)[0])).toBe(balance);
  });

  it("escribir el saldo que se ve, «1.501», paga el saldo exacto", async () => {
    respuestas.get_po_payments = {
      total: "1500.50", paid: "0", balance: "1500.50", fully_paid: false, payments: [],
    };
    expect(await manda(pago, "1.501")).toBe("1500.50");
  });

  describe("si falla la consulta de la moneda", () => {
    const saldo = (balance: string) => {
      respuestas.get_po_payments = { total: balance, paid: "0", balance, fully_paid: false, payments: [] };
    };
    const sinRed = () => {
      throw "sin conexión";
    };

    it("«1500.50» no se paga como 1500: muestra el error y no manda nada", async () => {
      saldo("3000.00");
      respuestas.get_setting = sinRed;
      expect(await rechaza(pago, "1500.50")).toMatch(/sin conexión/);
    });

    it("al confirmar pregunta de nuevo: si ya contesta, paga con centavos", async () => {
      saldo("3000.00");
      respuestas.get_setting = sinRed;
      await pago.abrir();
      await escribir(pago.input, "1500.50");
      enDolares();
      await click(pago.boton);
      await vi.waitFor(() => expect(llamadas(pago.cmd)).toHaveLength(1));
      expect(pago.leer(llamadas(pago.cmd)[0])).toBe("1500.5");
    });

    it("sin tocar paga el saldo exacto", async () => {
      saldo("3000.40");
      respuestas.get_setting = sinRed;
      await pago.abrir();
      await click(pago.boton);
      await vi.waitFor(() => expect(llamadas(pago.cmd)).toHaveLength(1));
      expect(pago.leer(llamadas(pago.cmd)[0])).toBe("3000.40");
    });

    it("escribir «3.000» paga 3000, no los 3000.40 del saldo", async () => {
      saldo("3000.40");
      respuestas.get_setting = sinRed;
      expect(await manda(pago, "3.000")).toBe("3000");
    });
  });

  it("«6.000» contra un saldo de 5000 se frena: antes pasaba como 6", async () => {
    await pago.abrir();
    await escribir(pago.input, "6.000");
    await click(pago.boton);
    expect((await el<HTMLElement>(pago.error)).textContent).toMatch(/supera el saldo/);
    expect(llamadas(pago.cmd)).toEqual([]);
  });
});

it("cerrar caja: la diferencia en vivo lee «2.000» como dos mil", async () => {
  await CAMPOS[1].abrir();
  await escribir("#caja-counted", "2.000");
  // Esperado 2000, contado 2000 → cuadra.
  expect(document.querySelector("#caja-diff")!.className).toContain("arqueo-ok");
});

it("cerrar caja en dólares: la diferencia en vivo cuenta los centavos", async () => {
  enDolares();
  respuestas.cash_arqueo = {
    session: { ...SESION, opening_cash: "12.50" }, cash_sales: "0", movements_in: "0", movements_out: "0",
  };
  await CAMPOS[1].abrir();
  await escribir("#caja-counted", "12,50");
  await vi.waitFor(() =>
    expect(document.querySelector("#caja-diff")!.className).toContain("arqueo-ok"),
  );
});

it("cerrar caja: si la moneda llega tarde, no reactiva el botón con el cierre en curso", async () => {
  let llegaMoneda = (_: unknown) => {};
  respuestas.get_setting = new Promise((ok) => (llegaMoneda = ok));
  respuestas.close_cash_session = new Promise(() => {}); // el servidor no contesta todavía
  await CAMPOS[1].abrir();
  await escribir("#caja-counted", "2.000");
  const boton = await el<HTMLButtonElement>("#caja-confirm");
  boton.click();
  await vi.waitFor(() => expect(llamadas("close_cash_session")).toHaveLength(1));
  llegaMoneda(null);
  await new Promise((r) => setTimeout(r, 20));
  expect(boton.disabled).toBe(true);
});

describe("los campos en filas dicen de qué línea son", () => {
  const etiquetas = (sel: string) =>
    [...document.querySelectorAll(sel)].map((i) => i.getAttribute("aria-label"));

  it("compras: y se renumeran al quitar una línea", async () => {
    montar(renderCompras);
    await click("#po-new");
    await click("#po-c-add");
    await click("#po-c-add");
    expect(etiquetas(".po-l-cost")).toEqual([1, 2, 3].map((n) => `Costo unitario, línea ${n}`));
    await click(".po-l-del");
    expect(etiquetas(".po-l-cost")).toEqual([1, 2].map((n) => `Costo unitario, línea ${n}`));
  });

  it("facturas", async () => {
    montar(renderFacturas);
    await click("#fac-add-item");
    expect(etiquetas('input[data-f="precio"]')).toEqual([1, 2].map((n) => `Precio unitario, línea ${n}`));
  });
});
