# Actualizaciones del cliente de escritorio

Cómo firmar una versión del cliente Tauri 2 y preparar los archivos que consume
su actualizador. Nada de esto publica: subir los archivos es un paso manual.

## Endpoint

`client/src-tauri/tauri.conf.json`, en `plugins.updater`:

```text
https://cdn.pharma-server.cl/updates/rutbusiness/{{target}}-{{arch}}/{{current_version}}
```

La respuesta es el JSON de la actualización, o 204/404 si no hay. Un fallo de red
no muestra nada y no bloquea el inicio de sesión (`client/src/updater.ts`).

Un fork que distribuya su propio cliente debe cambiar este endpoint y la clave
pública.

## Firma

El actualizador usa su propio par de claves (minisign), distinto de la firma
Authenticode del instalador. La pública va en `plugins.updater.pubkey`. La privada
no se guarda en el repositorio, en registros de CI ni en el servidor de
descargas. Si se pierde, los clientes instalados no pueden recibir actualizaciones
firmadas con otra clave.

`tauri build` con `createUpdaterArtifacts: true` necesita estas variables:

```text
TAURI_SIGNING_PRIVATE_KEY
TAURI_SIGNING_PRIVATE_KEY_PASSWORD
```

## Publicar una versión

1. Sube `version` en `client/src-tauri/tauri.conf.json` y en `client/package.json`.
2. Define las variables de firma y compila con `installer\client\build-client.ps1`
   o con `npx tauri build` dentro de `client/`.
3. Ejecuta `pwsh scripts\publish-updater-artifacts.ps1`. Deja el resultado en
   `dist-updater/` e imprime las rutas sugeridas.
4. Sube a mano el paquete, su `.sig` y el JSON.
5. Abre un cliente con la versión anterior y comprueba que se actualiza.

## Manifiesto

Como el endpoint incluye `{{current_version}}`, con hosting estático se publica un
archivo por cada versión instalada, todos apuntando a la nueva. La alternativa es
una regla en el servidor que ignore ese segmento.

```json
{
  "version": "0.1.1",
  "notes": "Corrige la impresión térmica",
  "pub_date": "2027-01-15T15:00:00Z",
  "platforms": {
    "windows-x86_64": {
      "signature": "<contenido del archivo .sig, en una línea>",
      "url": "https://cdn.pharma-server.cl/updates/rutbusiness/windows-x86_64/0.1.1/RutBusiness_0.1.1_x64-setup.nsis.zip"
    }
  }
}
```

Para cambiar la clave hay que publicar antes, con la clave anterior, una versión
que traiga la pública nueva.

Sin conexión a internet no hay actualización automática: se instala a mano.
