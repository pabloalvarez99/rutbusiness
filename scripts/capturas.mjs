// Capturas de la demo (scripts/demo.sh) en teléfono y escritorio, claro y oscuro.
//   DEMO_CAPTURAS=carpeta ./scripts/demo.sh
// Necesita playwright-core (PLAYWRIGHT_CORE) y Chrome o Chromium (CHROME).
import { mkdirSync } from "node:fs";

const { chromium } = await import(process.env.PLAYWRIGHT_CORE ?? "playwright-core");
const carpeta = process.env.DEMO_CAPTURAS;
mkdirSync(carpeta, { recursive: true });

const PANTALLAS = {
  telefono: { viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true },
  escritorio: { viewport: { width: 1280, height: 800 } },
};

const navegador = await chromium.launch({ executablePath: process.env.CHROME ?? "/usr/bin/chromium" });
try {
  for (const [pantalla, opciones] of Object.entries(PANTALLAS)) {
    for (const [tema, colorScheme] of [["claro", "light"], ["oscuro", "dark"]]) {
      const contexto = await navegador.newContext({ ...opciones, colorScheme, serviceWorkers: "block", locale: "es-CL" });
      const p = await contexto.newPage();
      p.on("pageerror", (e) => console.log(`${pantalla}/${tema}: error en la página: ${e.message}`));
      const foto = async (nombre) => {
        await p.waitForLoadState("networkidle");
        await p.waitForTimeout(600);
        await p.screenshot({ path: `${carpeta}/${pantalla}-${tema}-${nombre}.png` });
      };
      await p.goto(process.env.DEMO_URL);
      await foto("ingreso");
      await p.fill("#f-tenant", process.env.DEMO_PUESTO);
      await p.fill("#f-email", process.env.DEMO_CORREO);
      await p.fill("#f-password", process.env.DEMO_CLAVE);
      await p.click("#login-submit");
      await p.waitForSelector("[data-nav]", { state: "attached" });
      await foto("inicio");
      const secciones = await p.$$eval("[data-nav]", (es) => [...new Set(es.map((e) => e.dataset.nav))]);
      console.log(`secciones: ${secciones.join(" ")}`);
      for (const s of ["pos", "inventory", "clientes", "caja", "reports"].filter((s) => secciones.includes(s))) {
        // En teléfono el menú puede estar plegado: se pulsa igual.
        await p.locator(`[data-nav="${s}"]`).first().dispatchEvent("click");
        await foto(s);
      }
      await contexto.close();
    }
  }
} finally {
  await navegador.close();
}
