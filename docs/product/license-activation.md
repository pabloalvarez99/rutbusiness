# Activar una licencia

El núcleo funciona sin licencia, en el plan Free. Una licencia es un archivo
firmado con Ed25519 que el nodo verifica sin conexión. El repositorio no incluye
un emisor de licencias: solo las claves públicas con que se verifican.

## Estados

| Estado | Cuándo | Efecto |
|---|---|---|
| sin licencia | no existe `license.json` | plan Free |
| activa | `now <= expires_at`, o Free sin vencimiento | funciones de la licencia |
| en gracia | hasta 30 días después de `expires_at` | funciones de la licencia, con aviso |
| vencida | pasados los 30 días | las funciones de pago responden 402 |
| no válida | firma rota, esquema o `key_id` desconocido | plan Free y aviso en el registro |

El núcleo gratuito no se bloquea en ningún estado.

## Comandos

```text
pharma license verify <archivo>     # comprueba el archivo sin instalarlo
pharma license import <archivo>     # verifica y guarda en <data_dir>/license.json
pharma license status
pharma license features [--json]
pharma license export               # imprime la licencia activa
pharma license clear --force        # vuelve a Free; no borra datos
pharma license keys                 # claves públicas que acepta el binario
pharma license crl-import <archivo> # lista de revocación
```

El servidor en marcha no relee el archivo solo. Reinícialo o, con un token
`admin` u `owner`:

```powershell
curl.exe -X POST -H "Authorization: Bearer $token" `
  http://localhost:8080/api/v1/admin/license/reload
```

El cambio es atómico. Con un archivo roto o ausente la respuesta es 200 con plan
Free. `GET /api/v1/admin/license/status` muestra la licencia cargada.

## Errores comunes

- `firma inválida`: el archivo se modificó al copiarlo o editarlo, o lo firmó una
  clave que este binario no incluye.
- `key_id desconocido`: el binario es anterior a la rotación de esa clave.
- `schema_version` no soportada: el binario es anterior al formato de la licencia.
- 403 al recargar: el token no tiene rol `admin` u `owner`.

## Decisiones

En [`docs/adr`](../adr/README.md): ADR-0002 (Ed25519 sin conexión), ADR-0005 (el
núcleo no se bloquea), ADR-0006 (revocación) y ADR-0007 (rotación de claves).
