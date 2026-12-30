// Un día inventado en un puesto de feria: ventas, fiado y un gasto, por la API.
// Lo llama scripts/demo.sh; nada de esto es de una persona real.
const API = `${process.env.DEMO_URL}/api/v1`;
const cuenta = {
  tenant: process.env.DEMO_PUESTO,
  email: process.env.DEMO_CORREO,
  password: process.env.DEMO_CLAVE,
};

let token = "";
async function pedir(metodo, ruta, cuerpo) {
  const r = await fetch(`${API}${ruta}`, {
    method: metodo,
    headers: {
      "content-type": "application/json",
      ...(token && { authorization: `Bearer ${token}` }),
    },
    body: cuerpo && JSON.stringify(cuerpo),
  });
  const texto = await r.text();
  if (!r.ok) throw new Error(`${metodo} ${ruta} -> ${r.status}: ${texto}`);
  return texto ? JSON.parse(texto) : null;
}

token = (await pedir("POST", "/login", cuenta)).token;
const productos = (await pedir("GET", "/products")).filter((p) => Number(p.stock) >= 3);
if (productos.length < 3) throw new Error("el catálogo de demostración vino vacío");

await pedir("POST", "/cash-sessions", { register_name: "Caja", opening_cash: "20000" });
const clientes = [];
for (const name of ["Marta Inventada", "Don Pedro Inventado", "Señora Ana Inventada"]) {
  clientes.push(await pedir("POST", "/clientes", { name }));
}

const medios = ["pos_cash", "pos_cash", "pos_debit", "pos_fiado"];
for (let i = 0; i < 12; i++) {
  const p = productos[i % productos.length];
  const quantity = 1 + (i % 2);
  const total = String(Number(p.price) * quantity);
  const medio = medios[i % medios.length];
  await pedir("POST", "/pos/sale", {
    items: [{ product: p.id, product_name: p.name, quantity, unit_price: p.price }],
    payment_method: medio,
    ...(medio === "pos_cash" && { cash: total }),
    ...(medio === "pos_debit" && { card: total }),
    ...(medio === "pos_fiado" && { customer: clientes[i % clientes.length].id }),
  });
}

await pedir("POST", "/expenses", {
  category: "otros",
  description: "Bolsas y papel para envolver",
  amount: "4500",
  payment_method: "cash",
});
