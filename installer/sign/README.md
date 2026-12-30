# Firma del MSI con certificado autofirmado

Sirve para instalaciones en equipos propios o administrados. El certificado no
acumula reputación en Windows: sin importarlo, SmartScreen sigue avisando (ver
[el aviso](../../docs/install/smartscreen-warning.md)).

| Archivo | Qué hace | ¿Secreto? |
|---|---|---|
| `generate-pilot-cert.ps1` | genera `pilot.pfx` y `pilot.cer` | genera uno |
| `sign-msi.ps1` | firma un MSI o `.exe` y agrega sello de tiempo | lee la llave |
| `verify-signature.ps1` | muestra firma, sello de tiempo y confianza | no |
| `import-pilot-cert.ps1` | importa `pilot.cer` en el equipo que instala | no |

`pilot.pfx` es la llave privada: está en `.gitignore` y no se publica. El `.cer`
es público. Para firmar tus compilaciones, genera tu propio par.

## Firmar

```powershell
$env:PHARMA_CERT_PASSWORD = "<contraseña>"
pwsh installer/sign/generate-pilot-cert.ps1    # una vez
pwsh installer/sign/sign-msi.ps1 -MsiPath target/wix/pharma-server-<version>-x86_64.msi
pwsh installer/sign/verify-signature.ps1 -MsiPath target/wix/pharma-server-<version>-x86_64.msi
```

El sello de tiempo es necesario para que la firma siga siendo válida cuando venza
el certificado.

## En el equipo que instala

En una consola elevada:

```powershell
pwsh installer/sign/import-pilot-cert.ps1 -CerPath .\pilot.cer
```

Importar un certificado significa confiar en lo que se firme con él. Hazlo solo con
uno que conozcas.
