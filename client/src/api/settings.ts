// Admin settings wrappers (client/src-tauri/src/commands/settings.rs).
import { invoke } from "@tauri-apps/api/core";

/** A key/value admin setting (`/settings/{key}`). `value` is always a STRING;
 *  its meaning depends on the key (boolean "true"/"false", number, free text). */
export interface AdminSetting {
  key: string;
  value: string;
  updated_at: string;
}

/** GET /api/v1/settings/{key} (Bearer). Unset key → `null` (404 mapped). */
export function getSetting(
  serverUrl: string,
  key: string,
): Promise<AdminSetting | null> {
  return invoke<AdminSetting | null>("get_setting", { serverUrl, key });
}

/** PUT /api/v1/settings/{key} (Bearer, admin+). Upserts and returns the value. */
export function setSetting(
  serverUrl: string,
  key: string,
  value: string,
): Promise<AdminSetting> {
  return invoke<AdminSetting>("set_setting", { serverUrl, key, value });
}

// Copia de `Currency::decimals` (crates/domain/src/money.rs); toda otra moneda, 2.
// No sirve preguntarle al navegador: para COP dice 0 y el servidor guarda 2.
const DECIMALES: [codigos: string, decimales: number][] = [
  ["BIF CLP DJF GNF ISK JPY KMF KRW PYG RWF UGX UYI VND VUV XAF XOF XPF", 0],
  ["MGA MRU", 1],
  ["BHD IQD JOD KWD LYD OMR TND", 3],
];

/** Cuántos decimales tiene la moneda del negocio (`money.currency`). Sin
 *  configurar o mal escrita rige CLP, igual que en el servidor. */
export async function decimalesDeMoneda(serverUrl: string): Promise<number> {
  const guardada = (await getSetting(serverUrl, "money.currency"))?.value.trim() ?? "";
  const codigo = /^[a-z]{3}$/i.test(guardada) ? guardada.toUpperCase() : "CLP";
  return DECIMALES.find(([codigos]) => codigos.includes(codigo))?.[1] ?? 2;
}

/** Los decimales que necesita `parseMonto` para leer estos textos. Solo pregunta
 *  al servidor si alguno termina como si trajera centavos; un monto entero, que es
 *  el caso de siempre, no gasta un viaje. */
export async function decimalesPara(serverUrl: string, ...textos: string[]): Promise<number> {
  return textos.some((t) => /[.,]\d{1,2}$/.test(t.trim())) ? decimalesDeMoneda(serverUrl) : 0;
}
