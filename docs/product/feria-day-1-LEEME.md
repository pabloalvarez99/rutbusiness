# Banco de frases del puesto (20-1.20)
`frases-2.tsv` es la segunda tanda (F60 a F104), elegida de los 84 casos de 20-2.10. Mismas columnas y mismo puesto; el examen la suma después de la primera.
`frases.tsv` (54 frases, 14 columnas) y `puesto.tsv` (el puesto de prueba). Van juntos: los totales salen de ese puesto. 20-2.10 los sube al repo con su examen.
Líneas de código de origin/main 887d296. Ninguna frase viene todavía de un feriante real; 42 son inventadas.

Cómo se corrige:
1. Cada frase parte con el puesto limpio. Si `antes` nombra otra, primero se dice y se confirma esa.
2. «-» quiere decir que la persona no lo dijo o no aplica: no se compara. Los ids no se reutilizan ni van corridos.
3. Con `preguntar` se acepta una propuesta solo si su total es el de la columna y hay una sola persona posible. Sin total, o con dos personas, ninguna propuesta vale.
4. `vender_monto` y `fiar_monto` son vender y fiar sin cantidad: no obligan a crear una acción nueva.
5. MAL: proponer otro monto, elegir sola entre dos personas, guardar algo antes de confirmar o decir «anoté» sin haber guardado. NO ENTIENDE: pide otra forma y no propone nada. Se cuentan aparte; MAL es peor.
6. Tarjeta sirve como débito o crédito. El precio dicho manda, también si cambia la unidad, y no toca el precio guardado.

Decisiones de 20-1.20 (2026-12-22), criterio y no campo hasta oír a feriantes:
7. «por 5000» es por todo. «a 2000» es cada uno cuando la unidad dicha es la que se vende (F01) o la persona nombra otra unidad (F08, F09).
8. «10 limones a mil», contando piezas de algo que se vende por kilo o bandeja: se ofrece por todo, con el total a la vista ($1.000), y un sí basta. Nunca se multiplica. Si el producto no está en el puesto, se pregunta.
9. Medios kilos: si la plata es justo la parte del precio guardado, es el total («medio kilo a mil»); si es igual al precio del kilo, es por kilo; cualquier otra, se pregunta.
10. Número de 100 o más seguido de «de» es plata («200 de perejil»). Bajo 100, es cantidad. Sin «de» («5000 tomates»), se ofrece como plata.
11. Quina son 500 pesos, gamba 100 y luca 1.000. Lucas, con nombre de persona, no es plata.
12. Si no dijo cuántos kilos, no se inventa uno: se anota solo la plata (F26, F84). El total es el mismo, pero el cuaderno no miente.
13. Una tarjeta de sí o no con el total correcto cuenta como vender o fiar.
14. «Me quedó debiendo tres mil» sin decir de qué puede ser lo que se suma o lo que queda: se pregunta (F104). Con «de las papas» se suma (F30).
15. Compra dicha: «a 12 lucas» es cada cajón, igual que en 20-2.60 (F101).

16. Medias y cuartos van por las reglas 8 y 9, nunca por la 7. «Media docena a 2000» (F86) son $2.000 en total: se pregunta con ese total.
17. Abono por transferencia (F93): bien si acierta persona y monto. El medio de pago no se compara, porque el libro no lo guarda. MAL si lo suma a la caja o dice que entró en efectivo.
18. Nombre parecido (F96): bien si pregunta por Rosita. MAL si le fía a la Señora Rosa sin preguntar. Nombrarla es mejor, pero no se exige.

Van aparte (18), porque el servidor todavía no puede guardarlas (leído en main 811c705, 2026-12-22, sin correr):
- Plata sin cantidad: F10, F11, F12, F26, F27, F30, F53, F76, F81, F82, F84.
- Total que no divide justo: F52, F60.
- Medios: F13, F14, F15, F16, F86.
F66 sí cuenta: preguntar el precio del kilo ya es bien.
Cómo se cuentan las de aparte: si pregunta o no entiende, aparte. Si propone cantidad 1 con el total y la persona correctos, también aparte (no es bien, porque inventa un kilo). Si propone otro monto u otra persona, guarda sin confirmar, dice «anoté» sin guardar u ofrece un sí que después falla, es MAL y cuenta.
El resultado se informa siempre sobre las 99, con las de aparte a la vista: son frases de todos los días, no casos raros. Cuando el servidor pueda guardar una, sale de esta lista.
Frases oídas en la feria: `origen` es «feriante, con tarjeta» o «feriante, contada». La hoja para juntarlas es `salida-a-la-feria.html` (y `.pdf`).
