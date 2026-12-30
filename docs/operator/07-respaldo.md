# Respaldo de la información

Este capítulo es para el **administrador**. Explica qué es un respaldo, cómo
verificar que se está haciendo, y qué hacer para recuperar la información si
algún día hiciera falta.

> Toda la información del negocio (productos, stock, ventas, clientes,
> boletas) vive en el computador del local. Un **respaldo** es una copia de
> seguridad de esa información, por si el computador se daña o se roba. Tenerlo
> al día es lo que te deja dormir tranquilo.

## Qué es un respaldo en este sistema

El sistema guarda un **snapshot**: un único archivo comprimido
(`pharma-backup-<fecha>.tar.gz`) con toda la base de datos. Por defecto se
guarda en la carpeta `backups` dentro de los datos del servidor. Con ese archivo
se restaura la base en otro computador. No incluye la configuración ni las llaves
del servidor: las guarda el técnico aparte.

## Respaldo automático

El servidor saca un respaldo **solo, todas las noches** (por defecto a las 03:00
UTC, medianoche o 23:00 en Chile según la época) y conserva los últimos 14. El
técnico puede cambiar la hora y la retención. Necesita que el computador esté
encendido a esa hora.

### Cómo verificar que el respaldo nocturno corrió

1. Pide al técnico (o sigue su instructivo) para abrir la carpeta `backups`.
2. Mira que haya un archivo `pharma-backup-…` con la **fecha de hoy** (o de la
   última noche).
3. Si el archivo más nuevo tiene varios días, el respaldo automático no está
   corriendo: avisa al técnico.

Una buena rutina: el primer día de cada semana, mira que el respaldo más reciente
sea de la noche anterior.

## Respaldo manual (cuando quieras uno extra)

Antes de algo importante (actualizar el sistema, mover el computador) conviene
sacar un respaldo a mano. Lo hace el técnico o el administrador desde la consola
del servidor:

```text
pharma backup create
```

Esto genera un archivo nuevo en la carpeta `backups`. Para ver los respaldos
disponibles, del más nuevo al más viejo:

```text
pharma backup list
```

## Guarda una copia FUERA del computador

Un respaldo que vive en el **mismo** computador no sirve si ese computador se
daña o se roba. La regla de oro:

> Copia el archivo de respaldo más reciente a un **pendrive** o a un **disco
> externo** una vez por semana, y guárdalo en otro lugar. Si usas algún
> almacenamiento en la nube de tu confianza, también vale.

## Recuperar la información (restaurar)

Esto se hace **solo si pasó algo** (el computador se dañó, hay que reinstalar).
Lo ejecuta el técnico, porque **sobreescribe** la base actual y el servidor debe
estar **detenido** mientras se restaura:

```text
pharma backup restore <ruta-al-archivo.tar.gz>
```

Después se vuelve a iniciar el servicio y el negocio queda tal como estaba en la
fecha de ese respaldo.

> **Importante**: restaurar reemplaza todo lo que haya ahora por lo que estaba en
> el respaldo. Nunca lo hagas "para probar" sobre el negocio en uso — es una
> operación de emergencia. Ante la duda, llama al técnico.

## Resumen para el administrador

| Tarea | Cada cuánto | Quién |
|---|---|---|
| Verificar que el respaldo nocturno corrió | Semanal | Administrador |
| Copiar el respaldo a un pendrive / disco externo | Semanal | Administrador |
| Respaldo manual antes de un cambio importante | Cuando aplique | Técnico / Admin |
| Restaurar desde un respaldo | Solo en emergencia | Técnico |
