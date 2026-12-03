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
| **Mezclador** | **Entrada A** recibe la imagen acumulada hasta ese punto. **Entrada B** recibe la imagen de la capa que se va a mezclar. | Aplica el grafo y pulsa **Usar para mezclar capas** en el editor (un mezclador para todo el show), o elígelo para una capa, un grupo o la transición de una capa (consulta [Mezclar una capa, un grupo o una transición](#mezclar-una-capa-un-grupo-o-una-transicion)). Pulsa **Restaurar mezcla estándar** para desactivar el mezclador del show. |

## Construye el grafo y revisa la imagen

1. Usa **Añadir nodo** para buscar un nodo por su nombre; la lista está agrupada por categorías y descrita en la [referencia de nodos](#referencia-de-nodos). Arrastra el título del nodo para moverlo por el lienzo. Selecciónalo para editar sus entradas numéricas en el **Inspector**. Si dejas un campo numérico vacío, se usa el valor predeterminado que aparece en él.
2. Pulsa la **Salida** de un nodo y luego una entrada compatible de otro nodo, o arrastra desde la **Salida** hasta la entrada. Conecta **Imagen** con **Imagen** y **Número** con **Número**. Mira [Cables en el lienzo](#cables-en-el-lienzo) para mover, quitar o añadir nodos con los cables.
3. Selecciona el nodo de imagen que debe producir el resultado final y pulsa **Usar como salida del grafo**. El grafo necesita una salida de imagen y conexiones sin ciclos.
4. La **Previsualización** se actualiza al editar el borrador. Pulsa **Pausar** para congelar la imagen y **Reanudar** para continuar.

5. Las entradas numéricas sin cable muestran su valor en el nodo: mira [Valores y miniaturas en los nodos](#valores-y-miniaturas-en-los-nodos).

Los efectos y mezcladores pueden usar **Entradas de muestra** o **Show actual**. Para probar el borrador con el show, lanza un clip y deja abierto un monitor o una salida VJ. La previsualización toma las capas antes de los efectos de composición y del mapeo de salida. El efecto se muestra sobre la imagen mezclada. El mezclador combina las capas reales con el borrador. El borrador solo afecta a la previsualización hasta que lo apliques.

En un generador, **Duración del clip nuevo (s)** fija la duración inicial de los clips que crees con ese grafo. Para cambiar la duración de un clip existente, usa el inspector del clip.

El selector **Color** cambia los valores rojo, verde y azul de un nodo **Color uniforme** o **Tinte** cuando esas entradas están sin conectar. El canal alfa tiene su propio control.

### Cables en el lienzo

- **Quitar un cable.** Pulsa con **Alt** (**Opción** en macOS) el cable, o la entrada conectada en la que termina. Seleccionar el nodo que lo recibe y pulsar **Desconectar** en el Inspector hace lo mismo.
- **Mover un cable.** Arrastra desde una entrada conectada: el cable va con el puntero, aún unido a su salida. Suéltalo sobre otra entrada del mismo tipo para moverlo allí (sustituye el cable que esa entrada tuviera). Suéltalo sobre la entrada de la que venía, o sobre un nodo que no tenga esa entrada, para dejarlo como estaba. **Escape** lo devuelve a su sitio.
- **Soltar un cable o añadir un nodo con él.** Suelta un cable, arrastrado desde una salida o recogido de una entrada, sobre un lugar vacío del lienzo. Un cable recogido se quita. En ese punto se abre una búsqueda que lista solo los tipos de nodo que tienen una entrada del tipo del cable y que se permiten en este tipo de grafo (un nodo Medios, por ejemplo, no se ofrece en un efecto). Elige uno, o escribe para acotar la lista y pulsa **Intro** para el primero, y el nodo se añade allí con el cable conectado a su primera entrada compatible. **Escape** cierra la búsqueda y no añade nada. **Deshacer** devuelve un cable que se quitó.

El backend decide qué encaja: rechaza un cable de tipo equivocado, hacia el propio nodo, o hacia la **Velocidad** y el **Desfase** de un nodo Medios, que guardan números.

### Valores y miniaturas en los nodos

Una entrada sin cable muestra su número en su fila, en un pequeño indicador a la derecha. **Arrástralo** hacia los lados para cambiarlo (un píxel es un paso de la entrada; con **Mayús**, diez pasos), **haz doble clic** (o pulsa **Intro**) para escribir un valor y usa las flechas para ajustarlo. Si vacías el campo, vuelve al valor por defecto de la entrada, que el indicador muestra atenuado. Un arrastre completo es un solo paso de **Deshacer**. Una entrada que ofrece una elección (la forma de un **LFO**, un modo de **Mezcla**) muestra el nombre de la opción, que se elige en el Inspector. Los interruptores de una entrada expuesta y los canales de color de **Color uniforme**, **Tinte** o **Clave de croma** se ajustan en el Inspector, donde está el selector de color.

Cada nodo que produce una imagen muestra en su cabecera, a la derecha, una pequeña miniatura en vivo: el grafo dibujado con ese nodo como salida, como lo mostraría la **Previsualización**. La imagen se dibuja pequeña, unos pocos nodos cada vez y a unas cuatro por segundo, solo para los nodos a la vista y solo mientras la ventana está visible, así que cuesta poco. **Pausar** en la Previsualización también congela las miniaturas. Una miniatura conserva su última imagen cuando el borrador no se puede dibujar un momento, y un nodo que recuerda fotogramas (**Retroalimentación**, **Estelas**) empieza de nuevo en cada dibujo de su miniatura. **Miniaturas** en la barra sobre el lienzo las oculta ; la elección se conserva para la próxima vez.

### Controla un grafo desde la ventana VJ

Selecciona un nodo y marca **Mostrar en VJ** junto a una entrada numérica sin conectar. Dale un nombre al control y elige su **Tipo de control**: un **Número** con **Mínimo** y **Máximo**, o un **Interruptor** apagado o encendido. Un número nuevo toma el rango propio de la entrada, o de 0 a 1, ampliado al doble del valor si este es mayor. Una entrada con opciones, como el modo de **Fusión**, se muestra como un número: su rango va de la primera opción, 0, a la última. Aplica el grafo. El control aparece en el inspector del clip para un generador, en la fila del efecto para un efecto o en el inspector de Composición para el mezclador activo. Escribe un valor o arrástralo para cambiar la imagen en directo.

![Un nodo Solid color seleccionado en el editor de grafos: el inspector muestra su color y las entradas Red, Green, Blue y Alpha, con la opción de mostrar en VJ marcada para Blue y el control llamado Blue](./screenshots/graph-editor-expose.jpg)

Cada clip o efecto que usa el grafo guarda su propio valor de cada control, así que dos clips del mismo grafo pueden diferir. El valor del grafo es el valor por defecto del control: un clip o efecto que no se ha tocado lo muestra, y **Restablecer** en un efecto vuelve a él. Un valor se mantiene dentro del rango del control y un interruptor está exactamente apagado o encendido. Si cambias el tipo o el rango en el editor de grafos, todos los valores se ajustan a él, y si quitas un control desaparecen los valores, asignaciones y enlaces que lo usaban.

Un control del grafo se comporta como un ajuste integrado. Un número tiene el botón **~** para la [modulación](./vj-mode.md#modulation) sobre el rango del control, y en el modo de asignación puede asignarse a un control MIDI o a una dirección OSC y enlazarse a un mando del panel. Un interruptor también puede asignarse y enlazarse, como un número de 0 a 1 que se enciende a partir de la mitad, pero no puede modularse.

El mezclador que activas con **Usar para mezclar capas** es uno para todo el show, así que sus controles cambian el propio grafo y los comparten todos sus usos. Un mezclador elegido para una capa o un grupo guarda su propio valor de cada control, como un clip. Guarda el proyecto VJ para conservar los valores en disco. Si conectas un cable a una entrada expuesta, su control desaparece.

### Efectos incluidos

Los efectos de grafo incluidos se describen en [Graph · `graph`](./vj-effects.md) de la guía de efectos (en inglés): **Soft Glow** (brillo suave), **Echo Trails** (estelas de eco), **RGB Split** (separación RGB) y **Kaleido Mirror** (espejo caleidoscópico). Copia uno con **Presets incluidos → Editar una copia** para ver cómo está hecho y cambiarlo.

### Mezclar una capa, un grupo o una transición

Un grafo de mezclador puede mezclar una capa, un grupo o los clips de la transición de una capa, en lugar de un modo de fusión.

- **Una capa o un grupo.** En el menú de fusión de la tira de la capa, en el inspector de Capa o en la fila del grupo, elige el grafo en **Mezcladores de grafo**. Lista los tres [mezcladores incluidos](#mezcladores-incluidos) y todos los grafos de mezclador del proyecto. La capa se mezcla con lo que muestran las capas inferiores mediante el grafo: **Entrada A** es lo de abajo y **Entrada B** es la imagen de la capa, dibujada con su opacidad. El inspector de Capa o de Grupo muestra los controles del grafo, con sus propios valores para esa capa o grupo. En una capa funcionan como los controles de grafo de un clip: un botón **~** para la [modulación](./vj-mode.md#modulation), el modo de asignación para MIDI, OSC y teclas, y enlaces desde el panel de la capa. En un grupo pueden asignarse pero no modularse. Si eliges una fusión normal, el grafo se quita, y la fusión anterior no se recuerda: solo se usa de nuevo cuando el grafo se quita o falta en el proyecto. Una capa dentro de un grupo se mezcla con su propio grafo antes de dibujar la mezcla del grupo.
- **Una transición.** En el menú de transición bajo el fader **T** (o en el inspector de Capa), elige el grafo en **Mezcladores de grafo**. Al lanzar un clip en la capa, **Entrada A** es el clip que sale (vacía si la capa entra desde la nada), **Entrada B** es el clip que entra, y el nodo **Transición** da cuánto ha avanzado la transición, de 0 a 1. El grafo funciona durante toda la transición, con el tiempo de transición de la capa; en 1 muestra el clip nuevo. El resultado se dibuja sobre las capas inferiores con la fusión o el mezclador propios de la capa. Una transición con grafo usa los valores por defecto de sus controles, fijados en el editor de grafos. **Aleatorio** y el grafo se excluyen: elegir uno quita el otro. Una transición no ejecuta un grafo en una capa dentro de un grupo (el clip nuevo se funde entonces sobre el viejo sin más, como con cualquier modo de transición).

Fuera de una transición, un mezclador que lee el nodo **Transición** ve 1, así que un grafo hecho para transiciones muestra la capa completa cuando se usa como mezclador de capa. Si el grafo se borra del proyecto, la capa vuelve a su fusión y el menú muestra **Grafo ausente**. Los mezcladores siguen rechazando nodos de filtro y de medios, y un mezclador de grafo solo se dibuja en la GPU: la vista previa por CPU de un monitor sin GPU dibuja la fusión.

### Mezcladores incluidos

Cada mezclador incluido muestra la imagen que entra sobre la que sale mediante una máscara que el nodo **Transición** hace crecer de nada a todo. Copia uno con **Presets incluidos → Editar una copia** para cambiarlo. Aquí se nombran por su nombre de archivo.

| Preset | Nombre en archivo | Controles | Qué hace |
| --- | --- | --- | --- |
| **Barrido** | `builtin/wipe` | Ángulo, Suavidad | Un borde recto cruza la imagen con el Ángulo (0° desde la izquierda, 90° desde arriba), con un borde suave tan ancho como la Suavidad. |
| **Disolución con ruido** | `builtin/noise-dissolve` | Escala, Suavidad | La imagen se disuelve en manchas de ruido suave; una Escala mayor da manchas más pequeñas. |
| **Revelado circular** | `builtin/circle-reveal` | Suavidad, Centro X, Centro Y | Un círculo se abre desde el Centro y crece hasta cubrir la imagen. |

Para crear patrones, añade **Anillos**, **Damero**, **Ondas**, **Espiral** o **Túnel**. Conecta imágenes a **A** y **B**, y ajusta los controles numéricos del nodo para dar forma al patrón.

### Tiempo, tempo y audio

- **Tiempo** da los segundos transcurridos. En un clip de generador, sigue la posición de reproducción del clip.
- **Tempo** da el BPM actual del show. **Pulso** da la posición en pulsos. Conecta cualquiera a una entrada numérica y usa **Multiplicación**, **Suma** o **Seno** para dar forma a la señal. Por ejemplo, multiplica **Pulso** por aproximadamente `6.2832` y conecta el resultado a **Seno** para obtener un ciclo por pulso.
- **Graves**, **Medios**, **Agudos** y **Nivel de audio** proporcionan los niveles del audio analizado. Elige la fuente en **Preferencias → Análisis de audio** y deja abierto el medidor de nivel durante la prueba. El análisis se mantiene activo mientras el medidor está abierto o un parámetro de la cuadrícula tiene modulación de audio. Por ejemplo, conecta **Graves** a **Multiplicación** y su salida a **Tinte → Rojo** para que el canal rojo varíe con las frecuencias graves. Consulta [Modulación](./vj-mode.md#modulation).

### Filtros y retroalimentación

Un grafo sin filtros se dibuja en un solo paso, en el que cada nodo trabaja sobre un único píxel. Un **filtro** necesita a sus vecinos (**Desenfoque**, **Resplandor**, **Detección de bordes**, **Enfoque**) o los fotogramas anteriores (**Retroalimentación**, **Estelas**), así que el grafo se corta en cada uno: lo que lo alimenta se dibuja antes en una imagen propia, del tamaño de la salida, el filtro trabaja sobre ella y los nodos siguientes leen su imagen. Cada rama tiene su propio límite de muestras repetidas, así que un filtro también reinicia la cuenta.

- Los filtros funcionan en generadores y efectos. El grafo del mezclador es de un solo paso por ahora, y Xhape rechaza un filtro allí con "filters are not available in mixer graphs yet".
- Un grafo puede usar hasta 8 filtros que lleguen a su salida. Los nodos sueltos no cuentan.
- Un grafo sin filtros no tiene pasos ni imágenes extra, así que cuesta lo mismo que antes.
- **Retroalimentación** y **Estelas** guardan la última imagen que hicieron, por cada clip (o, en un efecto, por cada lugar de la pila). Se borra cuando el clip se lanza de nuevo o vuelve a empezar su bucle (su tiempo retrocede), cuando otro clip ocupa el lugar, cuando cambian los nodos del grafo y cuando la salida cambia de tamaño. Un clip que no se dibuja (su capa está apagada o su opacidad es 0) la libera. Se atenúa y se mueve según el tiempo desde el último fotograma, así que se ve igual a 30 que a 120 fotogramas por segundo, y se queda quieta mientras el clip está en pausa.
- Un desenfoque o un resplandor amplio lee unas pocas muestras de una cadena de copias más pequeñas de la imagen, así que su coste apenas crece con el radio. Cada filtro añade unos pasos a tamaño completo, por lo que conviene poner pocos en un grafo que corre en una salida grande.
- La [vista previa del grafo](#construye-el-grafo-y-revisa-la-imagen) dibuja un grafo con filtros como lo hace un clip, incluida la retroalimentación a lo largo del tiempo.

Prueba **Aros luminosos** (aros hacia **Resplandor**) y **Túnel de retroalimentación** (una estrella que destella con el pulso hacia **Retroalimentación** con zoom y rotación).

### Código de shader

El nodo **Shader** dibuja su imagen con código que escribes en [WGSL](https://www.w3.org/TR/WGSL/). Selecciónalo y edita **Código del shader (WGSL)** en el Inspector; el código se aplica al salir del cuadro o con **Ctrl+Intro** (**Comando+Intro** en macOS), y la vista previa muestra el resultado o el error. Un nodo nuevo empieza con un ejemplo breve, un degradado en movimiento. El código se guarda en el nodo (el campo `code`), así que viaja con el grafo, su archivo `.xhapegraph` y el proyecto.

El código es un conjunto de declaraciones de nivel de módulo: `fn`, `const`, `var<private>`, `alias` y `struct` auxiliares. Debe definir:

```wgsl
fn shade(uv: vec2f, size: vec2f, time: f32,
         a: f32, b: f32, c: f32, d: f32, e: f32, f: f32, g: f32, h: f32) -> vec4f
```

- `uv` es el punto de la imagen, de 0 a 1 desde la esquina superior izquierda. `size` es la imagen en píxeles y `time` los segundos de reproducción, como en el nodo **Tiempo**.
- `a` a `h` son los ocho números del nodo. Funcionan como cualquier entrada numérica: puedes conectarlos, escribirlos o exponerlos a la ventana VJ.
- Devuelve luz con su transparencia ya multiplicada, `vec4f(rgb * alpha, alpha)`, como hacen los demás nodos.
- `source(uv)` devuelve la imagen de **Origen** en `uv` (también con la transparencia multiplicada). Sin conectar es transparente, así que un shader también puede ser un generador.
- Todo lo que el grafo puede hacer en un píxel está a mano, por ejemplo `over_image(arriba, abajo)`.

Xhape renombra, para cada nodo Shader, todos los nombres de nivel superior que declara tu código y `source`, de modo que dos nodos pueden usar los mismos nombres auxiliares, en el mismo grafo, en un generador, un mezclador o un efecto. Se rechazan los atributos `@` (`@group`, `@fragment`…) y `override`, igual que declarar `source`, y el código está limitado a 32 KB. Un error aparece en la vista previa y al aplicar, con el nodo y la línea de su código, por ejemplo `shader node 3d5e (line 12): no definition in scope for identifier: 'colr'`. Un nodo Shader cuenta como 8 muestras para el límite de muestras repetidas.

#### Seguridad del shader

Un shader no puede tumbar el show, de tres maneras:

- **Los bucles están acotados.** Xhape añade un contador a cada `loop`, `while` y `for` de un nodo Shader (y de un archivo ISF importado). Todos los bucles de un nodo lo comparten, también los anidados, y un bucle que ha dado 1024 vueltas en total para un píxel se detiene. Un bucle que nunca termina termina, con lo que llevara calculado; un bucle normal, con `break`, `continue` y `continuing`, no cambia. WGSL no tiene recursión, así que los bucles son la única forma de tardar mucho. Escribe tu propio contador si necesitas más de 1024 pasos.
- **Un shader lento se rechaza al aplicar.** Al aplicar un grafo con un nodo Shader, se dibuja en pequeño (384 píxeles de ancho), ocho veces seguidas y otra vez con un color liso, y se toma la diferencia, así que solo cuenta el coste del shader. El tiempo de un dibujo se escala al tamaño de la composición: si pasa de 40 ms por fotograma, o de 20 ms solo la imagen pequeña, el grafo no se aplica y el mensaje da el tiempo estimado y el tamaño. Los clips siguen dibujando el grafo que tenían. Simplifica el shader y aplica de nuevo. La comprobación se omite si el equipo no tiene adaptador gráfico, y cubre los grafos generadores.
- **Una GPU perdida se sustituye.** Si el controlador gráfico se reinicia o pierde el dispositivo, las salidas, monitores y vistas previas crean uno nuevo y siguen, en lugar de quedarse en negro. Cada sustitución se anota en el registro.

Aun así, mantén el trabajo de un píxel pequeño: la salida se dibuja a la velocidad del vídeo.

Prueba **Plasma de shader**, un generador que es un único nodo Shader con dos controles expuestos.

### Medios en grafos

Un grafo generador puede traer una imagen de fuera con tres nodos y tratarla como cualquier otra (teñirla, desenfocarla, hacerle una clave, pasarla por **Desplazar**):

- **Medio** reproduce un vídeo, o muestra una imagen o un SVG, de los medios del proyecto (**Archivo → Medios…** los lista). Elígelo en el Inspector. **Velocidad** (1 es normal) y **Desfase** (segundos) fijan dónde está el vídeo en el tiempo del clip: reproduce el fotograma `(tiempo × velocidad + desfase)` y vuelve a empezar al terminar. Son números que fijas o expones como controles; no se pueden conectar.
- **Entrada en vivo** muestra la imagen más reciente de una cámara o capturadora, elegida en el Inspector. Se abre en el formato predeterminado del dispositivo, y un dispositivo que usan varios nodos o clips se abre una sola vez.
- **Texto** dibuja un bloque de texto: el texto, su tamaño (una fracción de la altura de la imagen), color, alineación y fuente. Es el mismo bloque que el generador **Texto**, en el centro de la imagen y en negrita.

Cada uno tiene una entrada **Opacidad**, que puedes conectar, y la imagen se ajusta a la salida conservando su proporción, sin nada alrededor. Un archivo sin conexión, un medio que el proyecto ya no tiene o un dispositivo desconectado no muestran nada (una imagen transparente) y nunca dan error. El grafo guarda solo el id del medio o el nombre del dispositivo, así que un archivo `.xhapegraph` los conserva tal cual y no muestra nada en un proyecto que no tenga ese medio.

- Los nodos de medios solo funcionan en grafos **generadores**. Xhape los rechaza en grafos de efecto y de mezclador con "media nodes are only available in generator graphs".
- Un grafo puede usar hasta 4 nodos de medios que lleguen a su salida.
- Un grafo con un nodo de medios se dibuja por pasadas, como uno con filtros, y cada nodo guarda en la GPU una imagen del tamaño de su origen.
- La [vista previa](#construye-el-grafo-y-revisa-la-imagen) del editor dibuja el grafo por sí solo, así que nada se reproduce: un nodo **Texto** se dibuja, un nodo **Medio** muestra su imagen (un vídeo en su **Desfase**) y una **Entrada en vivo** muestra su imagen solo mientras un clip ya tiene abierto ese dispositivo. Un archivo sin conexión o un dispositivo no abierto no muestran nada.

## Subgrafos y macros

Un **subgrafo** reúne varios nodos en una caja, para que un grafo grande siga siendo legible. No cambia nada en la imagen: los nodos siguen siendo nodos del grafo, así que los cables, las vistas previas, los controles expuestos, los valores de los clips, las asignaciones y la modulación funcionan como antes.

- Selecciona los nodos y pulsa **Agrupar** (**Ctrl+G**). Usa **Desagrupar** (**Ctrl+Mayús+G**) para deshacer la caja; sus nodos se quedan donde estaban. Ambos son también botones de la barra sobre el lienzo.
- La caja muestra el nombre del subgrafo y sus entradas y salidas. Las entradas son las que reciben un cable desde fuera (y las entradas de imagen sin cable); las salidas son los nodos que alimentan algo fuera, o la salida del grafo. Conecta cables a los puertos de la caja como a un nodo.
- Haz doble clic en la caja, o selecciónala y pulsa **Intro**, para **Abrir subgrafo**. Una ruta sobre el lienzo (**Grafo** › el nombre del subgrafo) vuelve atrás, y también **Esc**. Dentro, cada origen exterior aparece como una entrada (**Desde** su nodo) a la izquierda, y los nodos que salen del subgrafo como una salida (**Sale del subgrafo**) a la derecha. Puedes añadir nodos dentro.
- Los subgrafos no se anidan: un nodo está como mucho en un subgrafo, y hay como máximo 32 por grafo.
- Cámbiale el nombre en el Inspector (**Nombre del subgrafo**). Mover, copiar, duplicar y eliminar una caja se lleva sus nodos.

Una **macro** es un subgrafo que guardas para reutilizarlo, en este grafo o en cualquier otro del proyecto.

- Selecciona un subgrafo y elige **Guardar como macro…**, ponle un **Nombre de la macro** y pulsa **Guardar macro**. Una macro tiene una sola salida: el subgrafo necesita exactamente un nodo que salga de él (o que sea la salida del grafo), y Xhape lo rechaza con "a macro has one output" en caso contrario. El subgrafo pasa a ser una copia de la macro, marcada **Macro** y su nombre.
- La lista **Macros** de la barra lateral del editor muestra las macros del proyecto. Cámbiales el nombre allí, o usa **Eliminar macro**: sus copias siguen como subgrafos normales.
- Para usar una macro, abre **Añadir nodo** y busca: las macros están en **Macros**. Al elegir una se inserta una copia como subgrafo vinculado. Sus nodos cuentan para el límite de 64 nodos del grafo.
- Las copias están vinculadas. Cuando editas una copia, muestra **Editado**. **Actualizar macro** guarda los cambios de la copia en la macro y actualiza todas las copias en todos los grafos del proyecto. Los controles expuestos, los valores de los clips y las asignaciones de las copias se conservan donde el nodo y la entrada siguen existiendo. Si una actualización dejara algún grafo no válido, Xhape la rechaza y nombra ese grafo.
- **Desvincular** corta el vínculo, para cambiar una copia por separado.

Las macros viven en el proyecto. **Exportar grafo…** conserva los nodos de una copia de macro, pero el vínculo se pierde al importar el archivo en otro proyecto (la macro en sí no viaja).

## Referencia de nodos

Todos los nodos por categoría. Las entradas de cada nodo van en el orden del Inspector; una entrada numérica también puede recibir un cable de un nodo numérico. Las entradas de imagen sin cable ven negro transparente. Los colores son luz, como en el resto de Xhape. Los nodos de color trabajan sobre el color sin su transparencia y se la devuelven después. **Umbral**, **Clave de luma** y **Mapa de degradado** leen el brillo del color como las claves de luma de las capas. Una entrada con opciones (una forma de **LFO**, un modo de **Fusión**, un eje de **Espejo**) es un menú en el Inspector; si recibe un cable numérico, se redondea a la opción más cercana.

### Señales

| Nodo | Nombre en archivo | Entradas | Qué hace |
| --- | --- | --- | --- |
| **Número** | `scalar` | Valor | Un número constante. |
| **Tiempo** | `time` | – | Segundos de reproducción. |
| **Tempo** | `tempo` | – | El BPM del show. |
| **Pulso** | `beat` | – | La posición en pulsos. |
| **Graves** | `bass` | – | El nivel analizado de las frecuencias graves. |
| **Medios** | `mid` | – | El nivel analizado de las frecuencias medias. |
| **Agudos** | `treble` | – | El nivel analizado de las frecuencias agudas. |
| **Nivel de audio** | `level` | – | El nivel global analizado. |
| **Transición** | `transition` | – | Solo en grafos de mezclador. Cuánto ha avanzado una transición, de 0 a 1; 1 fuera de una transición. Consulta [Mezclar una capa, un grupo o una transición](#mezclar-una-capa-un-grupo-o-una-transicion). |
| **LFO** | `lfo` | Forma, Pulsos, Fase | Una onda de 0 a 1 que se repite cada Pulsos pulsos, así que sigue al BPM. Forma es seno, triángulo, sierra ascendente, sierra descendente o cuadrada; Fase la desplaza una fracción del ciclo. |
| **Aleatorio** | `random` | Pulsos, Semilla | Un número de 0 a 1 que cambia en cada paso de Pulsos pulsos y se mantiene entre pasos. Otra Semilla da otra secuencia. |

### Matemáticas

| Nodo | Nombre en archivo | Entradas | Qué hace |
| --- | --- | --- | --- |
| **Suma** | `add` | A, B | A más B. |
| **Resta** | `subtract` | A, B | A menos B. |
| **Multiplicación** | `multiply` | A, B | A por B. |
| **División** | `divide` | A, B | A dividido entre B; 0 cuando B es 0. |
| **Mínimo** | `min` | A, B | El menor de A y B. |
| **Máximo** | `max` | A, B | El mayor de A y B. |
| **Limitar** | `clamp` | Valor, Mínimo, Máximo | Mantiene Valor entre Mínimo y Máximo. |
| **Reasignar rango** | `remap` | Valor, Mínimo de entrada, Máximo de entrada, Mínimo de salida, Máximo de salida | Lleva Valor del rango de entrada al de salida (sin limitarlo). Un rango de entrada vacío da el mínimo de salida. |
| **Valor absoluto** | `abs` | Valor | Valor sin signo. |
| **Fracción** | `fract` | Valor | La parte de Valor tras la coma decimal. |
| **Redondeo hacia abajo** | `floor` | Valor | Valor redondeado hacia abajo a un entero. |
| **Escalón** | `step` | Borde, Valor | 0 por debajo de Borde, 1 desde Borde. |
| **Escalón suave** | `smoothstep` | Borde 0, Borde 1, Valor | 0 por debajo de Borde 0, 1 por encima de Borde 1 y una subida suave entre ambos. |
| **Potencia** | `power` | Base, Exponente | Base elevada a Exponente; se conserva el signo de Base y el resultado nunca es inválido. |
| **Seno** | `sine` | Valor | El seno de Valor en radianes. |

### Formas

| Nodo | Nombre en archivo | Entradas | Qué hace |
| --- | --- | --- | --- |
| **Círculo** | `circle` | Imagen, Radio | Mantiene Imagen dentro de un círculo y borra el resto. |
| **Rectángulo** | `rectangle` | Imagen, Anchura, Altura | Mantiene Imagen dentro de un rectángulo. |
| **Rectángulo redondeado** | `roundedRect` | Imagen, Anchura, Altura, Radio | Mantiene Imagen dentro de un rectángulo de esquinas redondeadas. |
| **Polígono** | `polygon` | Imagen, Lados, Radio, Rotación | Mantiene Imagen dentro de un polígono regular de 3 a 32 lados, con una esquina hacia arriba con rotación 0; la Rotación va en grados. |
| **Estrella** | `star` | Imagen, Puntas, Radio exterior, Radio interior, Rotación | Mantiene Imagen dentro de una estrella de 3 a 32 puntas; un radio interior menor afila las puntas. |
| **Aro** | `ring` | Imagen, Radio, Anchura | Mantiene Imagen sobre un aro: el contorno de un círculo con la anchura dada. |
| **Línea** | `line` | Imagen, Ángulo, Grosor, Longitud | Mantiene Imagen sobre una barra recta por el centro, a Ángulo grados. |

### Patrones y ruido

| Nodo | Nombre en archivo | Entradas | Qué hace |
| --- | --- | --- | --- |
| **Color uniforme** | `color` | Rojo, Verde, Azul, Alfa | Un color sobre toda la imagen. |
| **Degradado** | `gradient` | A, B, Ángulo, Desplazamiento | Una mezcla lineal de A a B según el Ángulo. |
| **Anillos** | `rings` | A, B, Densidad, Fase | Anillos concéntricos de B sobre A; la Fase los mueve hacia fuera. |
| **Damero** | `checkerboard` | A, B, Densidad, Fase | Un damero de A y B; la Fase lo desliza. |
| **Ondas** | `waves` | A, B, Densidad, Fase, Amplitud | Bandas onduladas de B sobre A; la Amplitud marca cuánto se curvan. |
| **Espiral** | `spiral` | A, B, Densidad, Fase | Brazos en espiral de B sobre A alrededor del centro. |
| **Túnel** | `tunnel` | A, B, Densidad, Fase | Nervaduras de B que se alejan hacia el centro sobre A. |
| **Ruido** | `noise` | A, B, Densidad, Fase | Mezcla A y B según un ruido de valor suave. La Densidad marca el grano; la Fase mueve el ruido en un bucle, así que una Fase de 1 es la imagen de 0. |
| **Ruido simplex** | `simplex` | A, B, Densidad, Fase | Mezcla A y B según un ruido simplex 2D: más redondeado y menos cuadriculado que Ruido. La Fase hace bucle como en Ruido. |
| **Ruido fractal** | `fbm` | A, B, Densidad, Fase, Octavas | Mezcla A y B según capas de ruido, cada una el doble de fina que la anterior (Octavas de 1 a 6): nubes y mármol. La Fase hace bucle como en Ruido. |
| **Voronoi** | `voronoi` | A, B, Densidad, Fase, Bordes | Mezcla A y B según celdas alrededor de puntos que derivan. Con Bordes 0 cada celda se sombrea por su distancia al punto; con 1 solo se dibujan los límites entre celdas. La Fase hace bucle. |

### Color

| Nodo | Nombre en archivo | Entradas | Qué hace |
| --- | --- | --- | --- |
| **Tinte** | `tint` | Imagen, Rojo, Verde, Azul, Alfa | Multiplica Imagen por un color. |
| **Tono, saturación, valor** | `hsv` | Imagen, Cambio de tono, Saturación, Valor | Gira el tono en grados y escala la saturación y el brillo (0 a 2). |
| **Niveles** | `levels` | Imagen, Negro, Blanco, Gamma | Estira de Negro a Blanco hasta el rango completo y curva los medios con Gamma. |
| **Brillo y contraste** | `brightnessContrast` | Imagen, Brillo, Contraste | Suma Brillo y escala por Contraste la distancia al gris medio. |
| **Invertir** | `invert` | Imagen, Cantidad | Cambia colores claros por oscuros; la Cantidad mezcla con el original. |
| **Umbral** | `threshold` | Imagen, Nivel, Suavidad | Negro por debajo de Nivel y blanco por encima, con un borde suave de Suavidad. |
| **Clave de luma** | `lumaKey` | Imagen, Nivel, Suavidad, Invertir | Hace transparentes las zonas oscuras; con Invertir 1 son las claras. |
| **Clave de croma** | `chromaKey` | Imagen, Rojo, Verde, Azul, Tolerancia, Suavidad | Hace transparente el color clave (verde por defecto). La Tolerancia es cuánto puede diferir un color y aun así desaparecer; la Suavidad lo difumina. |
| **Mapa de degradado** | `gradientMap` | Imagen, A, B | Sustituye Imagen por una mezcla de A (donde es oscura) a B (donde es clara), conservando su transparencia. |

### Distorsión y repetición

| Nodo | Nombre en archivo | Entradas | Qué hace |
| --- | --- | --- | --- |
| **Transformación** | `transform` | Imagen, X, Y, Escala, Rotación | Mueve, escala y gira Imagen. |
| **Instancias** | `instances` | Imagen, Columnas, Filas | Repite una copia completa de Imagen en cada celda de una cuadrícula. |
| **Mosaico** | `tile` | Imagen, Columnas, Filas, Desplazamiento X, Desplazamiento Y, Espejo | Repite Imagen en una cuadrícula. Los desplazamientos la desplazan (1 es un mosaico entero); con Espejo 1 se voltea un mosaico de cada dos para que los bordes encajen. |
| **Espejo** | `mirror` | Imagen, Eje | Refleja una mitad de Imagen sobre la otra: Horizontal copia la mitad izquierda a la derecha, Vertical la superior a la inferior y Ambos hace las dos. |
| **Caleidoscopio** | `kaleidoscope` | Imagen, Segmentos, Rotación | Pliega Imagen alrededor del centro en 2 a 32 cuñas en espejo. Solo la parte de Imagen a la derecha del centro alimenta las cuñas. |
| **Polar** | `polar` | Imagen, Rotación | Envuelve Imagen alrededor del centro: su eje horizontal pasa a ser el ángulo y el vertical la distancia al centro. |
| **Desplazar** | `displace` | Imagen, Mapa, Cantidad, Ángulo | Desplaza Imagen en la dirección del Ángulo según el brillo de Mapa: nada en gris medio, Cantidad (una fracción de la imagen) en blanco y en sentido contrario en negro. Un Mapa transparente no desplaza nada. |

### Composición

| Nodo | Nombre en archivo | Entradas | Qué hace |
| --- | --- | --- | --- |
| **Composición** | `over` | A, B | A delante de B, según su transparencia. |
| **Mezcla** | `mix` | A, B, Cantidad | Una mezcla de A a B. |
| **Fusión** | `blend` | Superior, Base, Modo, Cantidad | Fusiona Superior sobre Base con uno de los modos de fusión de capa (de Alpha a Luminosity), igual que una capa, con la Cantidad indicada. Consulta los [modos de fusión](./vj-blend-modes.md). |
| **Shader** | `shader` | Origen, A a H | Dibuja cada píxel con tu propia función WGSL `shade`. Origen es opcional; de A a H son números que lee el código. Consulta [Código de shader](#codigo-de-shader). |

### Filtros

Los filtros no forman parte del grafo del mezclador: úsalos en generadores y efectos. Un grafo puede usar hasta 8 (consulta [Filtros y retroalimentación](#filtros-y-retroalimentacion)). Hay que conectar Imagen.

| Nodo | Nombre en archivo | Entradas | Qué hace |
| --- | --- | --- | --- |
| **Desenfoque** | `blur` | Imagen, Radio | Un desenfoque gaussiano. El Radio es un porcentaje de la altura de la imagen, de 0 a 10, y con 0 Imagen queda como está. |
| **Resplandor** | `bloom` | Imagen, Umbral, Radio, Intensidad | Devuelve a la imagen un brillo de lo que supera el Umbral (en la escala de los pasos de color), desenfocado según el Radio (un porcentaje de la altura, de 0 a 10) y con la Intensidad indicada. |
| **Detección de bordes** | `edges` | Imagen, Fuerza | Dibuja los contornos de Imagen como luz blanca sobre transparente: un filtro Sobel sobre su brillo y su transparencia. Con Fuerza 1 un borde duro es blanco pleno; hasta 4 resalta los débiles. Usa Tinte o Mapa de degradado para darle color. |
| **Enfoque** | `sharpen` | Imagen, Cantidad | Suma la diferencia entre Imagen y un desenfoque de un píxel, Cantidad veces. Con 0 Imagen queda como está. |

### Retroalimentación y estelas

Estos dos recuerdan lo que dibujaron en el fotograma anterior. Consulta [Filtros y retroalimentación](#filtros-y-retroalimentacion) para saber cuándo empieza de nuevo esa memoria. Hay que conectar Imagen.

| Nodo | Nombre en archivo | Entradas | Qué hace |
| --- | --- | --- | --- |
| **Retroalimentación** | `feedback` | Imagen, Cantidad, Zoom, Rotación, Desfase X, Desfase Y | Dibuja Imagen sobre el fotograma anterior, que se agranda con el Zoom, gira con la Rotación, se mueve con los desfases y se atenúa con la Cantidad. La Cantidad es la parte que se conserva cada 60.º de segundo, el Zoom las veces que se agranda el fotograma viejo en ese tiempo, la Rotación va en grados por segundo y los desfases en fotogramas por segundo, a la derecha y hacia abajo. Túneles y espirales: da a Imagen algo de transparencia o tapará el fotograma viejo. |
| **Estelas** | `trails` | Imagen, Desvanecimiento | Conserva lo más brillante entre Imagen y el fotograma anterior, atenuado por el Desvanecimiento (la parte que se conserva cada 60.º de segundo): las estelas de todo lo que se mueve. |

### Entradas

| Nodo | Nombre en archivo | Entradas | Qué hace |
| --- | --- | --- | --- |
| **Entrada A** | `inputA` | – | En un efecto, la imagen entrante; en un mezclador, lo que muestran las capas inferiores. |
| **Entrada B** | `inputB` | – | En un mezclador, la capa que se fusiona. |
| **Medio** | `media` | Velocidad, Desfase, Opacidad | Un vídeo, imagen o SVG del proyecto, ajustado a la salida. Solo en grafos generadores. Ver [Medios en grafos](#medios-en-grafos). |
| **Entrada en vivo** | `liveInput` | Opacidad | La imagen más reciente de una cámara o capturadora. Solo en grafos generadores. |
| **Texto** | `text` | Opacidad | Un bloque de texto. Solo en grafos generadores. |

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

Prueba **Deriva cromática** para experimentar con el color. Sus cuatro nodos de **Color uniforme** alimentan dos nodos de **Degradado**. Cambia un color para verlo enseguida en la mezcla. La [referencia de generadores](./vj-generators.md#graph-graph) recoge los quince presets incluidos.

## Importar shaders ISF

**Importar grafo…** también abre un archivo de [Interactive Shader Format](https://isf.video/): `.fs`, `.frag` o `.isf`. Xhape lee su cabecera, convierte su GLSL a WGSL y abre un borrador con un nodo **Shader**. Un shader con una entrada de imagen se convierte en un grafo de **Efecto**, con **Entrada A** conectada a **Origen**; cualquier otro, en un **Generador**. Cada entrada del archivo pasa a ser un control expuesto con su etiqueta, su rango y su valor por defecto. Aplica el borrador para conservarlo.

| Entrada ISF | Se convierte en |
| --- | --- |
| `float` | Un control numérico de `MIN` a `MAX` (de 0 a 1 si faltan), un número del nodo. |
| `bool` | Un interruptor. |
| `long` | Un número entero del menor al mayor de sus `VALUES` (las etiquetas no se conservan). |
| `color` | Cuatro números, de rojo a alfa, de 0 a 1. |
| `point2D` | Dos números, X e Y. |
| `image` | La imagen de **Origen**. Solo se admite una. |

`TIME`, `RENDERSIZE`, `isf_FragNormCoord`, `gl_FragCoord` y `IMG_PIXEL`, `IMG_NORM_PIXEL`, `IMG_THIS_PIXEL`, `IMG_THIS_NORM_PIXEL` e `IMG_SIZE` funcionan como en ISF, con el origen abajo a la izquierda. `TIMEDELTA` vale 0 y `FRAMEINDEX` cuenta 60 por segundo.

Xhape rechaza, con un mensaje que explica el motivo: más de un paso en `PASSES`, buffers `PERSISTENT`, entradas `audio` y `audioFFT`, más de una entrada de imagen, cualquier otro tipo de entrada, entradas que necesiten más de 8 números en total (un `color` usa 4 y un `point2D` 2) y GLSL que no compila. Un archivo está limitado a 256 KB. El código importado es código Shader normal, así que puedes editarlo; sus bucles están acotados como los de cualquier nodo Shader (ver [Seguridad del shader](#seguridad-del-shader)).

## Deshaz, guarda y comparte

- El editor tiene su propio historial de borrador. Usa **Deshacer** y **Rehacer**, o **Ctrl+Z** y **Ctrl+Mayús+Z**. En macOS, usa **Comando** en lugar de **Ctrl**. El historial de la ventana principal registra los cambios aplicados al proyecto.
- **Aplicar grafo** añade o actualiza el grafo en el proyecto abierto. Para conservarlo en disco, guarda el proyecto VJ desde la ventana principal.
- **Exportar grafo…** escribe el grafo válido actual, con los cambios del borrador, en un archivo `.xhapegraph`. **Importar grafo…** abre ese archivo como un borrador nuevo. Aplícalo para añadir un grafo independiente al proyecto actual.
- Los subgrafos forman parte del grafo y van con él. Las macros forman parte del proyecto: **Aplicar grafo** las conserva, y **Actualizar macro** cambia todos los grafos que tengan una copia (se deshace desde el historial de la ventana principal).
