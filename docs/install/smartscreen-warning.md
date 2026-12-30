# Aviso de SmartScreen al instalar el MSI

El MSI no está firmado con un certificado Authenticode, así que Windows muestra
«Windows protegió tu PC» al abrirlo.

## Antes de continuar

Instala solo un MSI que hayas compilado tú o que venga de una fuente en la que
confíes. Si la fuente publica el SHA-256, compáralo:

```powershell
Get-FileHash .\pharma-server-<version>-x86_64.msi -Algorithm SHA256
```

## Continuar la instalación

1. En el aviso, haz clic en **Más información**.
2. Haz clic en **Ejecutar de todas formas**.
3. Sigue el asistente. Al terminar se abre `http://localhost:8080/app`.

## Instalación desde la línea de comandos

```powershell
msiexec /i pharma-server-<version>-x86_64.msi /passive
```

`/passive` muestra una interfaz mínima. `/quiet` no muestra nada y no abre la
aplicación al terminar; sirve para despliegues administrados.

Si tu organización bloquea la ejecución, pide a quien administra los equipos que
distribuya el MSI (Intune, SCCM o GPO) o que firme una compilación propia: ver
[`msi-build.md`](../ops/msi-build.md).
