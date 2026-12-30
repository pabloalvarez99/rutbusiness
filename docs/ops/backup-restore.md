# Respaldo y restauración

Código: `crates/api/src/v1/backup.rs` y la sección `[backup]` de la
configuración (ver
[`config/production.toml.example`](../../config/production.toml.example)).

## Qué se respalda

Un respaldo es un `pharma-backup-<fecha>.tar.gz` con:

- `surreal/`: la base SurrealKV completa, con todos los negocios. No hay volcado
  por negocio.
- `agent.key`: la identidad Ed25519 del nodo.

No incluye la configuración, `jwt.secret` ni la licencia.

Se guarda en `backups/`, junto a la carpeta de la base (`[db].path`). En la
instalación con MSI, bajo `%ProgramData%\PharmaServer\data\`.

Un respaldo tomado con el servicio en marcha puede quedar unos milisegundos
detrás del último commit; SurrealKV lo recupera al abrirlo. Para un respaldo sin
escrituras en curso, detén antes el servicio.

## Automático

`[backup].schedule` es un cron de 6 campos en UTC. Viene en `"0 0 3 * * *"`
(03:00 UTC). Vacío lo desactiva. Después de cada corrida se podan los respaldos
según `retention_count` (14 por defecto) y `retention_days` (`0` no poda por
antigüedad). Cada corrida registra ruta, tamaño y `sha256`.

## Manual

Con el servidor detenido, desde la línea de comandos:

```text
pharma backup create
pharma backup list
```

Con el servidor en marcha, un usuario `admin` u `owner` puede pedirlo por la API:

```powershell
$h = @{ Authorization = "Bearer $jwt" }
Invoke-RestMethod -Method Post -Headers $h `
  -Uri http://127.0.0.1:8080/api/v1/admin/backup
```

Responde 201 con `path`, `bytes`, `sha256`, `started_at` y `duration_ms`.

## Restaurar

Reemplaza la base actual. El servidor tiene que estar detenido.

```powershell
Stop-Service PharmaServer
pharma backup restore <ruta-al-respaldo.tar.gz> --dry-run
pharma backup restore <ruta-al-respaldo.tar.gz>
Start-Service PharmaServer
Invoke-RestMethod http://127.0.0.1:8080/health/ready
```

`--dry-run` valida el archivo sin tocar nada. Sin `--yes`, el comando pide
confirmación. La CLI usa `[db].path`, así que debe leer la misma configuración
que el servicio. Solo restaura `surreal/` y `agent.key`.

## Recomendaciones

- Copia los respaldos a otro disco o equipo. En el mismo disco no protegen de una
  falla de hardware.
- Prueba la restauración en otro equipo antes de usar el sistema en producción, y
  después cada cierto tiempo.
