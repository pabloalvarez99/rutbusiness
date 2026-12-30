// Entry point + the two-phase router (LoginView -> AppShell). ONE app, TWO
// phases — no second binary, no full SPA framework.
import "./brand.css"; // RutBusiness design system (tokens + rb-* components).
import { renderLogin } from "./views/login";
import { renderShell } from "./views/shell";
import { currentTheme, applyTheme } from "./views/configuracion";
import { checkForUpdates } from "./updater";
import type { SessionInfo } from "./api";

// Adopt the RutBusiness brand surface and apply the theme before the first paint.
document.body.classList.add("rb");
applyTheme(currentTheme());
// El margen para las barras del sistema solo aplica en la app nativa; en el
// navegador esas barras quedan fuera de la página.
if ("__TAURI_INTERNALS__" in window) document.documentElement.classList.add("native");

const root = document.querySelector<HTMLDivElement>("#app")!;

function showLogin(): void {
  renderLogin(root, (session: SessionInfo, serverUrl: string) => {
    showShell(session, serverUrl);
  });
}

function showShell(session: SessionInfo, serverUrl: string): void {
  renderShell(root, session, serverUrl, () => {
    showLogin();
  });
}

showLogin();

// Silent auto-update check — never blocks login, failures ignored.
void checkForUpdates();
