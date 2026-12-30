# Prueba del MSI en una máquina limpia

Comprueba que el MSI instala, el servicio corre, `/health/ready` responde 200 y la
desinstalación lo quita. Usa una máquina virtual Hyper-V que vuelve a un estado
limpio en cada corrida.

| Archivo | Dónde corre | Qué hace |
|---|---|---|
| `setup-vm.ps1` | anfitrión | crea la VM y guarda el snapshot `baseline` |
| `run-smoke.ps1` | anfitrión | vuelve a `baseline`, copia el MSI y corre la prueba |
| `smoke-install.ps1` | VM | instala, revisa y desinstala |

## Preparar, una vez

```powershell
Enable-WindowsOptionalFeature -Online -FeatureName Microsoft-Hyper-V -All   # y reiniciar
pwsh installer/smoke/setup-vm.ps1 -VmName PharmaSmoke -IsoPath C:\iso\windows.iso
Start-VM -Name PharmaSmoke
vmconnect.exe localhost PharmaSmoke
```

Dentro de la VM, completa la instalación de Windows, ejecuta
`Enable-PSRemoting -Force`, actualiza y apaga. Luego:

```powershell
pwsh installer/smoke/setup-vm.ps1 -VmName PharmaSmoke -SnapshotOnly
```

## Por versión

```powershell
pwsh installer/smoke/run-smoke.ps1 -VmName PharmaSmoke -MsiPath target\wix\pharma-server-<version>-x86_64.msi
```

Pide las credenciales de administrador de la VM. Sale con 0 si todo pasó: la
instalación termina bien, el servicio `PharmaServer` queda corriendo en menos de
60 segundos, `/health/ready` responde 200 y, tras desinstalar, el servicio ya no
existe. El log de instalación queda en `%TEMP%\pharma-smoke-install.log` dentro de
la VM.

Para una prueba rápida sin Hyper-V está [`../sandbox/smoke.wsb`](../sandbox/smoke.wsb)
(Windows Sandbox); hay que ajustar sus rutas a tu copia del repo.
