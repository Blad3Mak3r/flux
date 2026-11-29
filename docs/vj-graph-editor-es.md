---
lang: es
---

# Editor de grafos

[Read in English](./vj-graph-editor.md)

Abre un [proyecto VJ](./vj-mode.md) y elige **Ver → Editor de grafos**. El editor se abre en su propia ventana. Abre un grafo en **Grafos del proyecto**, o elige una **Plantilla de grafo** y pulsa **Nuevo grafo**.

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
4. Pulsa **Renderizar vista previa** para capturar un fotograma del borrador. Vuelve a renderizar tras cambiar el grafo o para ver el resultado en otro momento del reloj. Los efectos y mezcladores usan imágenes de muestra como entradas.

En un generador, **Duración del clip nuevo (s)** fija la duración inicial de los clips que crees con ese grafo. Para cambiar la duración de un clip existente, usa el inspector del clip.

Para crear patrones, añade **Anillos**, **Damero**, **Ondas**, **Espiral** o **Túnel**. Conecta imágenes a **A** y **B**, y ajusta los controles numéricos del nodo para dar forma al patrón.

### Tiempo, tempo y audio

- **Tiempo** da los segundos transcurridos. En un clip de generador, sigue la posición de reproducción del clip.
- **Tempo** da el BPM actual del show. **Pulso** da la posición en pulsos. Conecta cualquiera a una entrada numérica y usa **Multiplicación**, **Suma** o **Seno** para dar forma a la señal. Por ejemplo, multiplica **Pulso** por aproximadamente `6.2832` y conecta el resultado a **Seno** para obtener un ciclo por pulso.
- **Graves**, **Medios**, **Agudos** y **Nivel de audio** proporcionan los niveles del audio analizado. Elige la fuente en **Preferencias → Análisis de audio** y deja abierto el medidor de nivel durante la prueba. El análisis se mantiene activo mientras el medidor está abierto o un parámetro de la cuadrícula tiene modulación de audio. Por ejemplo, conecta **Graves** a **Multiplicación** y su salida a **Tinte → Rojo** para que el canal rojo varíe con las frecuencias graves. Consulta [Modulación](./vj-mode.md#modulation).

## Crea un generador de círculos

1. Elige la plantilla **Generador**, pulsa **Nuevo grafo** y ponle un nombre, por ejemplo **Círculo verde**.
2. Añade **Círculo**. Pulsa **Color uniforme → Salida del grafo** y luego **Círculo → Imagen**.
3. Selecciona **Círculo** y pon **Radio** en `0.35`. Pulsa **Usar como salida del grafo**. Puedes conservar el color predeterminado o seleccionar **Color uniforme** y ajustar sus valores de rojo, verde y azul.
4. Escribe `8` en **Duración del clip nuevo (s)** y pulsa **Renderizar vista previa**. Deberías ver un círculo de color sobre un fondo oscuro.
5. Pulsa **Aplicar grafo**. En la ventana principal del VJ, busca **Círculo verde** en **Generadores → Generadores de grafo**, arrástralo a una celda vacía y lanza el clip.

## Personaliza un preset incluido

1. En **Presets incluidos** del Editor de grafos, elige **Trama de líneas** y pulsa **Editar una copia**. El borrador se abre con **(copia)** en el nombre.
2. Selecciona **Instancias** y cambia **Columnas** de `16` a `8` para duplicar el espacio entre líneas. Pulsa **Renderizar vista previa** para comprobar el resultado.
3. Cambia el nombre del borrador y pulsa **Aplicar grafo**. Tanto el original como tu generador aparecen en **Generadores → Generadores de grafo**. Arrastra tu versión a una celda para usarla.

Prueba **Deriva cromática** para experimentar con el color. Sus cuatro nodos de **Color uniforme** alimentan dos nodos de **Degradado**. Cambia un color y vuelve a renderizar para ver el resultado en la mezcla. La [referencia de generadores](./vj-generators.md#graph-graph) recoge los nueve presets incluidos.

## Deshaz, guarda y comparte

- El editor tiene su propio historial de borrador. Usa **Deshacer** y **Rehacer**, o **Ctrl+Z** y **Ctrl+Mayús+Z**. En macOS, usa **Comando** en lugar de **Ctrl**. El historial de la ventana principal registra los cambios aplicados al proyecto.
- **Aplicar grafo** añade o actualiza el grafo en el proyecto abierto. Para conservarlo en disco, guarda el proyecto VJ desde la ventana principal.
- **Exportar grafo…** escribe el grafo válido actual, con los cambios del borrador, en un archivo `.flxgraph`. **Importar grafo…** abre ese archivo como un borrador nuevo. Aplícalo para añadir un grafo independiente al proyecto actual.
