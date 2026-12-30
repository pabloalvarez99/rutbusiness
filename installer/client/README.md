# Instalador del cliente de escritorio

Compila la app Tauri (`client/`) que se conecta al servidor por la red local. Es un
instalador distinto del MSI del servidor: un servidor y un cliente por caja.

## Compilar

```powershell
pwsh installer/client/build-client.ps1
pwsh installer/client/build-client.ps1 -ServerUrl "http://192.168.1.50:8080"
```

`-ServerUrl` deja la dirección del servidor incorporada (`VITE_SERVER_URL`).

Tauri produce un MSI y un instalador NSIS en `target/release/bundle/`, porque
`.cargo/config.toml` fija `target-dir` en la raíz. `client/src-tauri` está fuera
del workspace de Cargo, así que `cargo build` en la raíz no lo compila.

## Firmar

Con un certificado propio en `installer/sign/` (ver
[`../sign/README.md`](../sign/README.md)):

```powershell
$env:PHARMA_CERT_PASSWORD = "<contraseña>"
pwsh installer/client/build-client.ps1 -Sign
```

`sign-client.ps1 -MsiPath … -NsisPath …` firma artefactos ya compilados.

## Primer arranque

La pantalla de ingreso usa, en orden, el último servidor con el que se ingresó, la
dirección incorporada al compilar y `http://127.0.0.1:8080`. Sin ninguna de las
dos primeras se abre «Conexión avanzada», y «Probar conexión» verifica la
dirección antes de pedir credenciales.
