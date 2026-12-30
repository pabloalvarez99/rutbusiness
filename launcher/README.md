# Lanzador de escritorio (Windows)

Un acceso directo muestra una pantalla de inicio, asegura que el servidor esté
arriba y abre el panel en una ventana sin barra de direcciones.

| Archivo | Qué hace |
|---|---|
| `pharma-launcher.ps1` | Pantalla de inicio, arranque del servidor, espera y ventana. |
| `pharma-launcher.vbs` | Ejecuta el `.ps1` sin consola. El acceso directo apunta aquí. |
| `generate-icon.ps1` | Regenera `pharma.ico`. |

## Arranque

1. Si el puerto 8080 ya está escuchando, se usa ese servidor. Si no, inicia el
   servicio `PharmaServer` (pide elevación si hace falta). Sin servicio, ejecuta
   `target\release` o `target\debug\pharma-api.exe`.
2. Espera `200` en `/health/ready`, hasta 40 segundos.
3. Abre `http://127.0.0.1:8080/app` con Edge o Chrome en modo `--app`. Sin
   ninguno, usa el navegador predeterminado.

## Crear el acceso directo

```powershell
$repo    = 'C:\ruta\al\repo'
$desktop = [Environment]::GetFolderPath('Desktop')
$sh = New-Object -ComObject WScript.Shell
$s  = $sh.CreateShortcut((Join-Path $desktop 'Pharma Server.lnk'))
$s.TargetPath       = "$env:SystemRoot\System32\wscript.exe"
$s.Arguments        = "`"$repo\launcher\pharma-launcher.vbs`""
$s.WorkingDirectory = $repo
$s.IconLocation     = "$repo\launcher\pharma.ico,0"
$s.Save()
```

## Notas

- Sin el servicio instalado hace falta un binario: `cargo build -p api --release`.
- El servidor que arranca el lanzador queda corriendo. Se detiene con
  `Get-Process pharma-api | Stop-Process`.
- Sus logs están en `%LOCALAPPDATA%\PharmaServer\dev-server.log`.
- La ventana usa un perfil propio en `%LOCALAPPDATA%\PharmaServer\client-profile`.
- Otro host o puerto: `pharma-launcher.ps1 -BackendHost 127.0.0.1 -Port 8080`.
