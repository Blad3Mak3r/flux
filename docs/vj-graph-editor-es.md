---
lang: es
---

# Editor de grafos

[Read in English](./vj-graph-editor.md)

Abre un [proyecto VJ](./vj-mode.md) y elige **Ver → Editor de grafos**. El editor se abre en su propia ventana. Abre un grafo en **Grafos del proyecto**, o elige una **Plantilla de grafo** y pulsa **Nuevo grafo**.

![El editor de grafos con una copia del preset Chromatic Drift: la lista de nodos a la izquierda, el grafo de nodos Time, Multiply, Sine, Solid color, Gradient y Mix en el centro con Mix como salida del grafo, y el inspector y la vista previa a la derecha](./screenshots/graph-editor.jpg)

## Planifica el grafo

Decide qué imagen debe producir el grafo y dónde la vas a usar.

| Plantilla | Punto de partida | Dónde usarla |
| --- | --- | --- |
| **Generador** | **Color uniforme** ya está configurado como salida. | En **Generadores → Generadores de grafo**, arrastra el grafo aplicado a una celda para crear un clip. |
| **Efecto** | **Entrada A** deja pasar la imagen entrante. | En **Efectos → Efectos de grafo**, añade el grafo aplicado a la pila de efectos de un clip, una capa, un grupo o la composición. |
| **Mezclador** | **Entrada A** recibe la imagen acumulada hasta ese punto. **Entrada B** recibe la imagen de la capa que se va a mezclar. | Aplica el grafo y pulsa **Usar para mezclar capas** en el editor. Pulsa **Restaurar mezcla estándar** para desactivar el mezclador personalizado. |

## Construye el grafo y revisa la imagen

1. Usa **Añadir nodo** para buscar un nodo por su nombre. Arrastra el título del nodo para moverlo por el lienzo. Selecciónalo para editar sus entradas numéricas en el **Inspector**. Si dejas un campo numérico vacío, se usa el valor predeterminado que aparece en él.
2. Pulsa la **Salida** de un nodo y luego una entrada compatible de otro nodo. Conecta **Imagen** con **Imagen** y **Número** con **Número**. Para quitar un cable, selecciona el nodo que lo recibe y pulsa **Desconectar** junto a la entrada en el Inspector.
3. Selecciona el nodo de imagen que debe producir el resultado final y pulsa **Usar como salida del grafo**. El grafo necesita una salida de imagen y conexiones sin ciclos.
4. La **Previsualización** se actualiza al editar el borrador. Pulsa **Pausar** para congelar la imagen y **Reanudar** para continuar.

Los efectos y mezcladores pueden usar **Entradas de muestra** o **Show actual**. Para probar el borrador con el show, lanza un clip y deja abierto un monitor o una salida VJ. La previsualización toma las capas antes de los efectos de composición y del mapeo de salida. El efecto se muestra sobre la imagen mezclada. El mezclador combina las capas reales con el borrador. El borrador solo afecta a la previsualización hasta que lo apliques.

En un generador, **Duración del clip nuevo (s)** fija la duración inicial de los clips que crees con ese grafo. Para cambiar la duración de un clip existente, usa el inspector del clip.

El selector **Color** cambia los valores rojo, verde y azul de un nodo **Color uniforme** o **Tinte** cuando esas entradas están sin conectar. El canal alfa tiene su propio control.

### Controla un grafo desde la ventana VJ

Selecciona un nodo y marca **Mostrar en VJ** junto a una entrada numérica sin conectar. Dale un nombre al control y elige su **Tipo de control**: un **Número** con **Mínimo** y **Máximo**, o un **Interruptor** apagado o encendido. Un número nuevo toma el rango propio de la entrada, o de 0 a 1, ampliado al doble del valor si este es mayor. Aplica el grafo. El control aparece en el inspector del clip para un generador, en la fila del efecto para un efecto o en el inspector de Composición para el mezclador activo. Escribe un valor o arrástralo para cambiar la imagen en directo.

![Un nodo Solid color seleccionado en el editor de grafos: el inspector muestra su color y las entradas Red, Green, Blue y Alpha, con la opción de mostrar en VJ marcada para Blue y el control llamado Blue](./screenshots/graph-editor-expose.jpg)

Cada clip o efecto que usa el grafo guarda su propio valor de cada control, así que dos clips del mismo grafo pueden diferir. El valor del grafo es el valor por defecto del control: un clip o efecto que no se ha tocado lo muestra, y **Restablecer** en un efecto vuelve a él. Un valor se mantiene dentro del rango del control y un interruptor está exactamente apagado o encendido. Si cambias el tipo o el rango en el editor de grafos, todos los valores se ajustan a él, y si quitas un control desaparecen los valores, asignaciones y enlaces que lo usaban.

Un control del grafo se comporta como un ajuste integrado. Un número tiene el botón **~** para la [modulación](./vj-mode.md#modulation) sobre el rango del control, y en el modo de asignación puede asignarse a un control MIDI o a una dirección OSC y enlazarse a un mando del panel. Un interruptor también puede asignarse y enlazarse, como un número de 0 a 1 que se enciende a partir de la mitad, pero no puede modularse.

El mezclador es uno para todo el show, así que sus controles cambian el propio grafo y los comparten todos sus usos. Guarda el proyecto VJ para conservar los valores en disco. Si conectas un cable a una entrada expuesta, su control desaparece.

Para crear patrones, añade **Anillos**, **Damero**, **Ondas**, **Espiral** o **Túnel**. Conecta imágenes a **A** y **B**, y ajusta los controles numéricos del nodo para dar forma al patrón.

### Tiempo, tempo y audio

- **Tiempo** da los segundos transcurridos. En un clip de generador, sigue la posición de reproducción del clip.
- **Tempo** da el BPM actual del show. **Pulso** da la posición en pulsos. Conecta cualquiera a una entrada numérica y usa **Multiplicación**, **Suma** o **Seno** para dar forma a la señal. Por ejemplo, multiplica **Pulso** por aproximadamente `6.2832` y conecta el resultado a **Seno** para obtener un ciclo por pulso.
- **Graves**, **Medios**, **Agudos** y **Nivel de audio** proporcionan los niveles del audio analizado. Elige la fuente en **Preferencias → Análisis de audio** y deja abierto el medidor de nivel durante la prueba. El análisis se mantiene activo mientras el medidor está abierto o un parámetro de la cuadrícula tiene modulación de audio. Por ejemplo, conecta **Graves** a **Multiplicación** y su salida a **Tinte → Rojo** para que el canal rojo varíe con las frecuencias graves. Consulta [Modulación](./vj-mode.md#modulation).

## Crea un generador de círculos

1. Elige la plantilla **Generador**, pulsa **Nuevo grafo** y ponle un nombre, por ejemplo **Círculo verde**.
2. Añade **Círculo**. Pulsa **Color uniforme → Salida del grafo** y luego **Círculo → Imagen**.
3. Selecciona **Círculo** y pon **Radio** en `0.35`. Pulsa **Usar como salida del grafo**. Puedes conservar el color predeterminado o seleccionar **Color uniforme** y ajustar sus valores de rojo, verde y azul.
4. Escribe `8` en **Duración del clip nuevo (s)**. Deberías ver un círculo de color sobre un fondo oscuro en la previsualización.
5. Pulsa **Aplicar grafo**. En la ventana principal del VJ, busca **Círculo verde** en **Generadores → Generadores de grafo**, arrástralo a una celda vacía y lanza el clip.

## Personaliza un preset incluido

1. En **Presets incluidos** del Editor de grafos, elige **Trama de líneas** y pulsa **Editar una copia**. El borrador se abre con **(copia)** en el nombre.
2. Selecciona **Instancias** y cambia **Columnas** de `16` a `8` para duplicar el espacio entre líneas. Comprueba el resultado en la previsualización.
3. Cambia el nombre del borrador y pulsa **Aplicar grafo**. Tanto el original como tu generador aparecen en **Generadores → Generadores de grafo**. Arrastra tu versión a una celda para usarla.

Prueba **Deriva cromática** para experimentar con el color. Sus cuatro nodos de **Color uniforme** alimentan dos nodos de **Degradado**. Cambia un color para verlo enseguida en la mezcla. La [referencia de generadores](./vj-generators.md#graph-graph) recoge los nueve presets incluidos.

## Deshaz, guarda y comparte

- El editor tiene su propio historial de borrador. Usa **Deshacer** y **Rehacer**, o **Ctrl+Z** y **Ctrl+Mayús+Z**. En macOS, usa **Comando** en lugar de **Ctrl**. El historial de la ventana principal registra los cambios aplicados al proyecto.
- **Aplicar grafo** añade o actualiza el grafo en el proyecto abierto. Para conservarlo en disco, guarda el proyecto VJ desde la ventana principal.
- **Exportar grafo…** escribe el grafo válido actual, con los cambios del borrador, en un archivo `.xhapegraph`. **Importar grafo…** abre ese archivo como un borrador nuevo. Aplícalo para añadir un grafo independiente al proyecto actual.
