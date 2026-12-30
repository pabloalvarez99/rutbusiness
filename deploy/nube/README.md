# Nube de feria: cómo se despliega

Una caja Linux con `pharma-api` y Caddy adelante. La base queda en el disco de la caja y varios
puestos comparten la misma. Este es el único camino de despliegue del repo.

**Aquí no se compra nada.** La guía parte de una caja que ya se tiene. Pagar una espera una
medición guardada y el sí de Pablo:
[ADR-0024](../../docs/adr/0024-nube-solo-con-numero.md).

La caja necesita:

- Linux x86_64 con systemd, y una glibc 2.36 o más nueva (Debian 12, Ubuntu 24.04).
- `curl`, y los puertos 80 y 443 abiertos ([`ufw.ejemplo`](./ufw.ejemplo)). El 8080 no se abre: la API
  escucha solo en `127.0.0.1`.
- Un nombre de sitio cuyo DNS ya apunte a la caja. Sin eso, Caddy no consigue el certificado.
- Un alias de `ssh` en tu `~/.ssh/config`; aquí se llama `nube`. La dirección y la cuenta van ahí,
  nunca en el repo.

## 1. Compilar

En tu computador, con docker:

```bash
bash deploy/nube/compilar.sh
```

Compila el último commit; lo que no tiene commit no entra. Al final dice qué carpeta subir:
`~/.cache/rutbusiness-nube/versiones/<commit>`.

## 2. Subir

```bash
scp -r ~/.cache/rutbusiness-nube/versiones/<commit> nube:
ssh nube
```

Todo lo que sigue es dentro de la caja.

## 3. Instalar

Solo la primera vez, crea `/etc/rutbusiness/api.env` con un secreto nuevo, sin mostrarlo:

```bash
sudo bash ~/<commit>/configurar.sh
```

Si `api.env` ya existe, no lo toca.

Después, la primera vez y con cada versión nueva:

```bash
sudo bash ~/<commit>/instalar.sh ~/<commit>
```

- Antes de cambiar nada revisa la carpeta, `api.env` y el puerto. Si algo está mal, dice qué y sale.
- Detiene la API unos segundos, pone la versión nueva y espera a que esté lista. Si no lo está en
  60 segundos, sale con error y dice por qué. `RB_ESPERA` cambia esos segundos.
- Se puede repetir. Si se cortó a la mitad, el mismo comando la termina.
- Deja encendida la copia diaria.
- No empieza si encuentra `pharma-api.service`, de la instalación anterior: primero se mudan los datos.

Las versiones quedan en `/opt/rutbusiness/versiones/` y `/opt/rutbusiness/actual` apunta a la que está
en uso. Para volver a una anterior, se instala desde ahí:

```bash
sudo bash /opt/rutbusiness/versiones/<commit>/instalar.sh /opt/rutbusiness/versiones/<commit>
```

La base no vuelve atrás con la versión. Antes de cambiar a una que trae migraciones, saca una copia
(más abajo).

## 4. Caddy

Una vez, con [Caddy 2](https://caddyserver.com/docs/install#debian-ubuntu-raspbian) ya instalado:

```bash
cd /opt/rutbusiness/actual
sudo install -d -o caddy -g caddy /var/log/caddy
sudo install -m 644 Caddyfile /etc/caddy/Caddyfile
sudo install -D -m 644 caddy-nombre.conf /etc/systemd/system/caddy.service.d/rutbusiness.conf
sudo nano /etc/systemd/system/caddy.service.d/rutbusiness.conf   # CAMBIAME por el nombre del sitio
sudo systemctl daemon-reload
sudo systemctl restart caddy
```

`instalar.sh` no toca Caddy. Si una versión nueva cambia el `Caddyfile`, se copia de nuevo y se
reinicia Caddy.

Caddy contesta 404 en `/docs`, `/metrics`, `/agent/*`, `/api/v1/admin/backup` y `/app`. El motivo de
cada una está en el [`Caddyfile`](./Caddyfile). `/var/log/caddy` no se copia a notas ni a tickets:
puede traer claves.

## 5. Comprobar

```bash
sudo bash /opt/rutbusiness/actual/comprobar.sh
```

Sale 0 solo si todo está bien. Si no, cada `FAIL` dice qué falta. Revisa la versión instalada,
`api.env` (nunca muestra un valor), que la API esté lista y no escuche hacia afuera, y que por el
nombre del sitio Caddy atienda y tenga cerradas esas rutas. Pregunta desde la misma caja: el DNS y los
puertos se miran desde otro lado, con `https://<nombre>/health/ready`.

El APK se arma con `-Prb.urlNube=https://<nombre>`; así la app no pregunta ninguna dirección. Cada
puesto crea su negocio desde la app.

## La copia diaria

Cada noche `backup.sh` detiene la API, guarda `data-*.tar.gz` en `/var/backups/rutbusiness` y la
enciende de nuevo. Conserva 7 días. La copia queda en el mismo disco: si se pierde la caja, se pierde
con ella.

```bash
sudo systemctl start backup-rutbusiness.service      # una copia ahora
systemctl list-timers backup-rutbusiness.timer       # cuándo es la próxima
sudo systemctl edit backup-rutbusiness.service       # otro destino: Environment=DESTINO=...
```

El destino se cambia con `systemctl edit`, porque `instalar.sh` vuelve a escribir la unidad.

## Los logs

`journalctl -u rutbusiness-api -f`. Para que no llenen el disco:

```bash
sudo install -D -m 644 /opt/rutbusiness/actual/journald-rutbusiness.conf /etc/systemd/journald.conf.d/rutbusiness.conf
sudo systemctl restart systemd-journald
```

## Probar estos guiones

```bash
bash deploy/nube/probar.sh
```

Ensaya la instalación completa sin tocar tu máquina, con la API y `systemctl` de mentira y Caddy de
verdad.
