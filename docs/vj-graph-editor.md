# Graph editor

[Leer en español](./vj-graph-editor-es.md)

Open a [VJ project](./vj-mode.md) and choose **View → Graph editor**. The editor opens in its own window. Open a graph under **Project graphs**, or choose a **Graph template** and click **New graph**.

![The Graph editor with a copy of the Chromatic Drift preset: the node list on the left, the graph of Time, Multiply, Sine, Solid color, Gradient and Mix nodes in the middle with Mix as the graph output, and the Inspector and preview on the right](./screenshots/graph-editor.jpg)

## Plan the graph

Choose what the graph will produce and where you will use it.

| Template | Starting point | Where to use it |
| --- | --- | --- |
| **Generator** | **Solid color** already set as the output | Under **Generators → Graph generators**, drag the applied graph onto a cell to create a clip. |
| **Effect** | **Input A** passes through the incoming image | Under **Effects → Graph effects**, add the applied graph to a clip, layer, group or composition effects stack. |
| **Mixer** | **Input A** passes through the image accumulated so far. **Input B** supplies the layer image being blended in. | Apply the graph, then either select **Use for layer blending** in the editor (one mixer for the whole show), or pick it for one layer, one group or a layer's transition (see [Mix a layer, a group or a transition](#mix-a-layer-a-group-or-a-transition)). **Restore standard blending** turns the show's mixer off. |

## Build and preview

1. Use **Add node** to find a node by name; the list is grouped by category and described in the [node reference](#node-reference). Drag its title to position it on the canvas. Select a node to edit its numeric inputs in the **Inspector**. An empty numeric field uses the default shown in the field.
2. Click a node's **Output**, then click a compatible input on another node, or drag from the **Output** to the input. Connect **Image** to **Image** and **Number** to **Number**. See [Wire on the canvas](#wire-on-the-canvas) to move, remove or add nodes with the wires.
3. Select the image-producing node that should supply the final picture and click **Use as graph output**. The graph needs an image output and connections without loops.
4. The **Preview** updates as you edit the draft. Use **Pause** to hold the picture and **Resume** to continue.

5. Unwired number inputs show their value on the node: see [Values and thumbnails on the nodes](#values-and-thumbnails-on-the-nodes).

Effects and mixers can use **Sample inputs** or **Current show**. To try the draft with the show, launch a clip and keep a VJ monitor or output open. The preview takes the layers before composition effects and output mapping. An effect previews on the blended image. A mixer previews by blending the actual layers with the draft. The draft affects only the preview until applied.

For generators, **New clip duration (s)** sets the initial length of clips created from that graph. To change the length of an existing clip, use its clip inspector.

The **Colour** picker edits the red, green and blue values of a **Solid color** or **Tint** node when those inputs are unwired. Alpha has its own control.

### Wire on the canvas

- **Remove a wire.** **Alt+click** (**Option+click** on macOS) the wire, or the connected input it ends in. Selecting the receiving node and clicking **Disconnect** in the Inspector does the same.
- **Move a wire.** Drag from a connected input: the wire comes with the pointer, still attached to its output. Drop it on another input of the same type to move it there (it replaces any wire that input had). Drop it on the input it came from, or on a node that has no such input, to leave it as it was. **Escape** puts it back.
- **Let a wire go, or add a node with it.** Drop a wire, dragged from an output or picked up from an input, on empty canvas. A picked-up wire is removed. A search opens at that point, listing only the node kinds that have an input of the wire's type and are allowed in this kind of graph (a Media node is not offered in an effect, for example). Choose one, or type to narrow the list and press **Enter** for the first, and the node is added there with the wire connected to its first matching input. **Escape** closes the search and adds nothing. **Undo** brings back a wire that was removed.

The backend decides what fits: it refuses a wire of the wrong type, to the node itself, or to the **Speed** and **Offset** of a Media node, which hold numbers.

### Values and thumbnails on the nodes

An input with no wire shows its number on its row, in a small readout on the right. **Drag** it sideways to change it (one pixel is one step of the input; hold **Shift** for ten steps), **double-click** it (or press **Enter**) to type a value, and use the arrow keys to step it. Clearing the field goes back to the input's default, which the readout shows dimmed. A whole drag is one step of **Undo**. An input that offers a choice (an **LFO** shape, a **Blend** mode) shows the name of the option, which is chosen in the Inspector. Toggles of an exposed input and the colour channels of a **Solid color**, **Tint** or **Chroma key** are set in the Inspector, where the colour picker is.

Each node that makes an image shows a small live thumbnail in its header: the graph drawn with that node as its output, as the **Preview** would show it. The picture is drawn small, a few nodes at a time at about four a second, only for the nodes on screen and only while the window is visible, so it costs little. **Pause** in the Preview holds the thumbnails too. A thumbnail keeps its last picture when the draft cannot be drawn for a moment, and a node that remembers frames (**Feedback**, **Trails**) starts again at each draw in its thumbnail. **Thumbnails** in the bar above the canvas hides them; the choice is kept for next time.

### Control a graph from the VJ window

Select a node and check **Expose in VJ** beside an unwired numeric input. Give the control a name and choose its **Control type**: a **Number** with a **Minimum** and **Maximum**, or a **Toggle** that is off or on. A new number takes the input's own range, or 0 to 1, widened to twice the value when that is larger. An input that offers a choice, such as a **Blend** mode, is exposed as a number: its range runs from the first option, 0, to the last. Apply the graph. The control appears in the clip inspector for a generator, in the effect row for an effect, or in the Composition inspector for the active mixer. Type a value or scrub it to change the picture live.

![A Solid color node selected in the Graph editor: the Inspector shows its colour, Red, Green, Blue and Alpha inputs, with Expose in VJ checked for Blue and the control named Blue](./screenshots/graph-editor-expose.jpg)

Each clip or effect that uses the graph keeps its own value of every control, so two clips of one graph can differ. The value in the graph is the control's default: a clip or effect that was never changed shows it, and **Reset** on an effect goes back to it. A value is kept inside the control's range, and a toggle is exactly off or on. Changing the type or range in the Graph editor brings every value into it, and removing a control drops the values, mappings and links that used it.

A graph control behaves like a built-in setting. A number has a **~** button for [modulation](./vj-mode.md#modulation) over the control's range, and in map mode it can be [mapped](./remote-control.md) to a MIDI control or an OSC address and linked to a dashboard knob. A toggle can be mapped and linked too, as a number from 0 to 1 that is on from one half, but it cannot be modulated.

The mixer you activate with **Use for layer blending** is one for the whole show, so its controls change the graph itself and are shared by every use of it. A mixer picked for a layer or a group keeps its own value of every control, like a clip does. Save the VJ project to keep the values on disk. Connecting a wire to an exposed input removes its control.

### Built-in effects

The graph effects built in are listed in [Graph · `graph`](./vj-effects.md) of the effects guide: **Soft Glow**, **Echo Trails**, **RGB Split** and **Kaleido Mirror**. Copy one with **Built-in presets → Edit a copy** to see how it is made and change it.

### Mix a layer, a group or a transition

A mixer graph can mix one layer, one group or the clips of a layer's transition, in place of a blend mode.

- **A layer or a group.** In the blend menu of the layer strip, the Layer inspector or the group's row, pick the graph under **Graph mixers**. It lists the three [built-in mixers](#built-in-mixers) and every mixer graph of the project. The layer is then mixed with what the layers below show by the graph: **Input A** is what is below and **Input B** is the layer's picture, drawn at its opacity. The Layer or Group inspector shows the graph's controls, with their own values for that layer or group. On a layer they work like a clip's graph controls: a **~** button for [modulation](./vj-mode.md#modulation), map mode for MIDI, OSC and keys, and links from the layer's dashboard. On a group they can be mapped but not modulated. Picking a normal blend takes the graph away, and a blend picked before is not remembered: the blend is only used again when the graph is cleared or missing from the project. A layer inside a group is mixed with its own graph before the group's mix is drawn.
- **A transition.** In the transition menu under the **T** fader (or the Layer inspector), pick the graph under **Graph mixers**. When a clip is launched on the layer, **Input A** is the clip leaving (clear when the layer comes in from nothing), **Input B** is the clip arriving, and the **Transition** node gives how far the transition is, from 0 to 1. The graph runs for the whole transition, at the layer's transition time; at 1 it shows the new clip. The result is drawn over the layers below with the layer's own blend or mixer. A transition graph uses the default values of its controls, set in the Graph editor. **Random** and the graph are exclusive: picking either takes the other away. A transition does not run a graph in a layer inside a group (the new clip is then blended over the old one flat, as with any transition mode).

Outside a transition, a mixer that reads the **Transition** node sees 1, so a graph made for transitions shows the layer whole when it is used as a layer's mixer. If the graph is deleted from the project, the layer goes back to its blend and the menu shows **Graph missing**. Mixers still refuse filter and media nodes, and a graph mixer draws on the GPU only: the CPU preview of a monitor without a GPU draws the blend.

### Built-in mixers

Each built-in mixer shows the arriving picture over the leaving one through a mask that the **Transition** node grows from nothing to everything. Copy one with **Built-in presets → Edit a copy** to change it. They are named by their file name below.

| Preset | File name | Controls | What it does |
| --- | --- | --- | --- |
| **Wipe** | `builtin/wipe` | Angle, Softness | A straight edge sweeps across the picture at the Angle (0° from the left, 90° from the top), with a soft border as wide as the Softness. |
| **Noise Dissolve** | `builtin/noise-dissolve` | Scale, Softness | The picture dissolves in patches of smooth noise; a larger Scale makes smaller patches. |
| **Circle Reveal** | `builtin/circle-reveal` | Softness, Centre X, Centre Y | A circle opens from the Centre and grows until it covers the picture. |

For patterned images, add **Rings**, **Checkerboard**, **Waves**, **Spiral** or **Tunnel**. Connect image sources to **A** and **B**, then adjust the node's numeric controls to shape the pattern.

### Time, tempo and audio

- **Time** gives elapsed seconds. In a generator clip, it follows the clip's playback position.
- **Tempo** gives the current show BPM. **Beat** gives the running beat position. Connect either to a numeric input, using **Multiply**, **Add** or **Sine** to shape the signal. For example, multiply **Beat** by about `6.2832` and send that to **Sine** for one cycle per beat.
- **Bass**, **Mid**, **Treble** and **Audio level** supply the analysed audio levels. Set the source in **Preferences → Audio analysis** and keep the level meter open while testing. The analysis stays running while the meter is open or a grid parameter has an audio modulation. For example, connect **Bass** through **Multiply** to **Tint → Red** to vary the red channel with the low frequencies. See [Modulation](./vj-mode.md#modulation).

### Filters and feedback

A graph without filters is drawn in one pass, where each node works on a single pixel. A **filter** needs its neighbours (**Blur**, **Bloom**, **Edge detect**, **Sharpen**) or the frames before it (**Feedback**, **Trails**), so the graph is cut at each one: what feeds a filter is drawn first into a picture of its own, the size of the output, the filter works on that, and the nodes after it read its picture. Each branch has its own limit of repeated samples, so a filter also starts the count again.

- Filters work in generators and effects. The mixer's graph is one pass for now, and Xhape refuses a filter there with "filters are not available in mixer graphs yet".
- A graph can use up to 8 filters that reach its output. Detached nodes do not count.
- A graph with no filter has no extra pass and no extra picture, so it costs what it did.
- **Feedback** and **Trails** keep the last picture they made, for each clip (or, in an effect, for each place in the stack). It is cleared when the clip is launched again or loops (its time goes back), when another clip takes the place, when the graph's nodes change and when the output changes size. A clip that is not drawn (its layer is off, or its opacity is 0) lets go of it. It fades and moves by the time since the last frame, so it looks the same at 30 and at 120 frames a second, and it holds still while the clip is paused.
- A wide blur or bloom reads a few taps of a chain of smaller copies of the picture, so its cost hardly grows with its radius. Each filter adds a few full-size passes, so put few of them in a graph that runs on a big output.
- The [graph preview](#build-and-preview) draws a graph with filters the way a clip does, including feedback over time.

Try **Glow Rings** (rings into **Bloom**) and **Feedback Tunnel** (a star, flashing on the beat, into **Feedback** with zoom and rotation).

### Shader code

The **Shader** node draws its picture from code you write in [WGSL](https://www.w3.org/TR/WGSL/). Select it and edit **Shader code** in the Inspector; the code applies when you leave the box or press **Ctrl+Enter** (**Command+Enter** on macOS), and the preview shows the result or the error. A new node starts with a short example, a moving gradient. The code is stored in the node (the `code` field), so it travels with the graph, its `.xhapegraph` file and the project.

The code is a set of module-level declarations: helper `fn`s, `const`s, `var<private>`s, `alias`es and `struct`s. It must define:

```wgsl
fn shade(uv: vec2f, size: vec2f, time: f32,
         a: f32, b: f32, c: f32, d: f32, e: f32, f: f32, g: f32, h: f32) -> vec4f
```

- `uv` is the place in the picture, 0 to 1 from the top left. `size` is the picture in pixels and `time` the seconds of playback, as in the **Time** node.
- `a` to `h` are the node's eight numbers. They work like any number input: wire them, type them or expose them to the VJ window.
- Return light with its transparency multiplied in, `vec4f(rgb * alpha, alpha)`, as the other nodes do.
- `source(uv)` returns the **Source** image at `uv` (also premultiplied). Left unwired it is transparent, so a shader can also be a generator.
- Everything the graph can do in a pixel is in reach, such as `over_image(top, bottom)`.

Xhape renames every top-level name your code declares, and `source`, for each Shader node, so two nodes may use the same helper names, in the same graph, in a generator, a mixer or an effect. `@` attributes (`@group`, `@fragment`…) and `override` are refused, as is a declaration of `source`, and the code is limited to 32 KB. A mistake shows in the preview and when you apply, naming the node and the line of its code, for example `shader node 3d5e (line 12): no definition in scope for identifier: 'colr'`. A Shader node counts as 8 samples toward the limit of repeated samples.

#### Shader safety

A shader cannot take the show down, in three ways:

- **Loops are bounded.** Xhape adds a counter to every `loop`, `while` and `for` in a Shader node (and in an imported ISF file). All the loops of one node share it, nested ones included, and a loop that has run 1024 times in total for one pixel stops. A loop that never ends therefore ends, with whatever it had computed; an ordinary loop, with `break`, `continue` and `continuing`, is not changed. WGSL has no recursion, so loops are the only way to run long. Write your own count if you need more than 1024 steps.
- **A slow shader is refused when you apply.** Applying a graph with a Shader node draws it small (384 pixels wide), eight times in one go and again with a plain colour, and takes the difference, so only the cost of the shader counts. The time of one draw is scaled to the size of the composition: over 40 ms a frame, or over 20 ms for the small picture alone, and the graph is not applied, with the estimated time and the size in the message. The clips keep drawing the graph they had. Simplify the shader and apply again. The check is skipped when the computer has no graphics adapter, and covers generator graphs.
- **A lost GPU is replaced.** If the graphics driver resets or drops the device, the outputs, monitors and previews make a new one and carry on, instead of staying black. Each replacement is written to the log.

Keep the work of one pixel small all the same: the output is drawn at video rate.

Try **Shader Plasma**, a generator that is one Shader node with two exposed controls.

### Media in graphs

A generator graph can bring a picture from outside into the graph with three nodes, and treat it like any other image (tint it, blur it, key it, put it through **Displace**):

- **Media** plays a video, or shows an image or SVG, from the project's media (**File → Media…** lists them). Pick it in the Inspector. **Speed** (1 is normal) and **Offset** (seconds) set where the video is at the clip's time: it plays frame `(time × speed + offset)`, looping at its end. They are numbers you set or expose as controls; they cannot be wired.
- **Live input** shows the newest picture of a camera or capture card, chosen in the Inspector. It is opened in the device's default format, and a device that two nodes or clips use is opened once.
- **Text** draws a text block: the text, its size (a share of the picture's height), colour, alignment and font. It is the same block as the **Text** generator, in the middle of the picture, bold.

Each has an **Opacity** input, which you can wire, and the picture is fitted into the output with its shape kept, with nothing around it. A file that is offline, an asset the project no longer has, or a device that is not connected shows nothing (a transparent picture), never an error. The graph stores only the asset's id or the device's name, so a `.xhapegraph` file keeps them as they are and shows nothing in a project that has no such asset.

- Media nodes work in **generator** graphs only. Xhape refuses them in effect and mixer graphs with "media nodes are only available in generator graphs".
- A graph can use up to 4 media nodes that reach its output.
- A graph with a media node is drawn in passes, like one with filters, and each node keeps a picture on the GPU the size of its source.
- The [graph preview](#build-and-preview) in the editor draws the graph by itself, so nothing plays: a **Text** node is drawn, a **Media** node shows its picture (a video at its **Offset**), and a **Live input** shows its picture only while a clip already has that device open. A file that is offline or a device that is not open shows nothing.

## Subgraphs and macros

A **subgraph** gathers some nodes into one box, so a big graph stays readable. It changes nothing in the picture: the nodes are still the graph's own nodes, so wires, previews, exposed controls, clip values, mappings and modulation work as before.

- Select the nodes and press **Group** (**Ctrl+G**). Use **Ungroup** (**Ctrl+Shift+G**) to dissolve the box; its nodes stay where they were. Both are also buttons in the toolbar above the canvas.
- The box shows the subgraph's name and its inputs and outputs. The inputs are the ones wired from outside (and the image inputs left unwired); the outputs are the nodes that feed something outside, or the graph output. Wire to the ports of the box as you would to a node.
- Double-click the box, or select it and press **Enter**, to **Open subgraph**. A breadcrumb above the canvas (**Graph** › the subgraph's name) goes back, and so does **Esc**. Inside, each outside source appears as an entry (**From** its node) on the left, and the nodes that leave the subgraph as an exit (**Leaves the subgraph**) on the right. You can add nodes inside.
- Subgraphs do not nest: a node is in one subgraph at most, and there are at most 32 per graph.
- Rename it in the Inspector (**Subgraph name**). Moving, copying, duplicating and deleting a box carry its nodes with it.

A **macro** is a subgraph you keep to use again, in this graph or in any other graph of the project.

- Select a subgraph and choose **Save as macro…**, give it a **Macro name** and press **Save macro**. A macro has one output: the subgraph needs exactly one node that leaves it (or is the graph output), and Xhape refuses with "a macro has one output" otherwise. The subgraph becomes a copy of the macro, marked **Macro** and its name.
- The **Macros** list in the editor sidebar shows the project's macros. Rename one there, or **Delete macro**: its copies stay as plain subgraphs.
- To use a macro, open **Add node** and search: the macros are under **Macros**. Picking one inserts a copy as a linked subgraph. Its nodes count towards the graph's 64-node limit.
- Copies are linked. When you edit a copy, it shows **Edited**. **Update macro** saves the copy's changes to the macro and updates every copy in every graph of the project. Exposed controls, clip values and mappings of the copies are kept where the node and input still exist. If an update would make any graph invalid, Xhape refuses it and names that graph.
- **Unlink** cuts the link, so you can change one copy on its own.

Macros live in the project. **Export graph…** keeps the nodes of a macro copy, but the link is dropped when the file is imported into another project (the macro itself does not travel).

## Node reference

Every node by category. A node's own inputs are listed in the order of the Inspector; a number input can instead take a wire from a number node. Image inputs left unwired see transparent black. Colours are light, as in the rest of Xhape. The colour nodes work on the colour without its transparency and put it back afterwards. **Threshold**, **Luma key** and **Gradient map** read the brightness of the colour as the layer luma keys do. An input that offers a choice (an **LFO** shape, a **Blend** mode, a **Mirror** axis) is a menu in the Inspector; wired from a number, it is rounded to the nearest option.

### Signals

| Node | File name | Inputs | What it does |
| --- | --- | --- | --- |
| **Number** | `scalar` | Value | A constant number. |
| **Time** | `time` | – | Seconds of playback. |
| **Tempo** | `tempo` | – | The show BPM. |
| **Beat** | `beat` | – | The running beat position. |
| **Bass** | `bass` | – | The analysed low-frequency level. |
| **Mid** | `mid` | – | The analysed mid-frequency level. |
| **Treble** | `treble` | – | The analysed high-frequency level. |
| **Audio level** | `level` | – | The analysed overall level. |
| **Transition** | `transition` | – | Mixer graphs only. How far a transition is, from 0 to 1; 1 outside a transition. See [Mix a layer, a group or a transition](#mix-a-layer-a-group-or-a-transition). |
| **LFO** | `lfo` | Shape, Beats, Phase | A wave from 0 to 1 that repeats every Beats beats, so it stays locked to the BPM. Shape is sine, triangle, saw up, saw down or square; Phase shifts it by a share of a cycle. |
| **Random** | `random` | Beats, Seed | A number from 0 to 1 that changes at each step of Beats beats and holds between steps. Another Seed gives another sequence. |

### Math

| Node | File name | Inputs | What it does |
| --- | --- | --- | --- |
| **Add** | `add` | A, B | A plus B. |
| **Subtract** | `subtract` | A, B | A minus B. |
| **Multiply** | `multiply` | A, B | A times B. |
| **Divide** | `divide` | A, B | A divided by B; 0 when B is 0. |
| **Minimum** | `min` | A, B | The smaller of A and B. |
| **Maximum** | `max` | A, B | The larger of A and B. |
| **Clamp** | `clamp` | Value, Minimum, Maximum | Keeps Value between Minimum and Maximum. |
| **Remap** | `remap` | Value, Input minimum, Input maximum, Output minimum, Output maximum | Moves Value from the input range to the output range (not clamped). An empty input range gives the output minimum. |
| **Absolute value** | `abs` | Value | Value without its sign. |
| **Fraction** | `fract` | Value | The part of Value after the decimal point. |
| **Floor** | `floor` | Value | Value rounded down to a whole number. |
| **Step** | `step` | Edge, Value | 0 below Edge, 1 from Edge up. |
| **Smoothstep** | `smoothstep` | Edge 0, Edge 1, Value | 0 below Edge 0, 1 above Edge 1, and a smooth rise between. |
| **Power** | `power` | Base, Exponent | Base raised to Exponent; the sign of Base is kept and the result never becomes invalid. |
| **Sine** | `sine` | Value | The sine of Value in radians. |

### Shapes

| Node | File name | Inputs | What it does |
| --- | --- | --- | --- |
| **Circle** | `circle` | Image, Radius | Keeps Image inside a circle and clears the rest. |
| **Rectangle** | `rectangle` | Image, Width, Height | Keeps Image inside a rectangle. |
| **Rounded rectangle** | `roundedRect` | Image, Width, Height, Radius | Keeps Image inside a rectangle with rounded corners. |
| **Polygon** | `polygon` | Image, Sides, Radius, Rotation | Keeps Image inside a regular polygon of 3 to 32 sides, with a corner pointing up at rotation 0; Rotation is in degrees. |
| **Star** | `star` | Image, Points, Outer radius, Inner radius, Rotation | Keeps Image inside a star of 3 to 32 points; a smaller inner radius makes sharper points. |
| **Ring** | `ring` | Image, Radius, Width | Keeps Image on a ring: a circle outline of the given width. |
| **Line** | `line` | Image, Angle, Thickness, Length | Keeps Image on a straight bar through the centre, at Angle degrees. |

### Patterns and noise

| Node | File name | Inputs | What it does |
| --- | --- | --- | --- |
| **Solid color** | `color` | Red, Green, Blue, Alpha | One colour over the whole picture. |
| **Gradient** | `gradient` | A, B, Angle, Offset | A straight blend from A to B along Angle. |
| **Rings** | `rings` | A, B, Density, Phase | Concentric rings of B on A; Phase moves them outwards. |
| **Checkerboard** | `checkerboard` | A, B, Density, Phase | A chequered pattern of A and B; Phase slides it. |
| **Waves** | `waves` | A, B, Density, Phase, Amplitude | Wavy bands of B on A; Amplitude sets how much they bend. |
| **Spiral** | `spiral` | A, B, Density, Phase | Spiral arms of B on A winding round the centre. |
| **Tunnel** | `tunnel` | A, B, Density, Phase | Ribs of B receding into the centre over A. |
| **Noise** | `noise` | A, B, Density, Phase | Mixes A and B by smooth value noise. Density sets the grain; Phase moves the noise round a loop, so a Phase of 1 is the picture of 0. |
| **Simplex noise** | `simplex` | A, B, Density, Phase | Mixes A and B by 2D simplex noise: rounder and less grid-like than Noise. Phase loops like Noise. |
| **Fractal noise** | `fbm` | A, B, Density, Phase, Octaves | Mixes A and B by layers of noise, each twice as fine as the last (Octaves 1 to 6): clouds and marble. Phase loops like Noise. |
| **Voronoi** | `voronoi` | A, B, Density, Phase, Edges | Mixes A and B by cells round drifting points. Edges 0 shades each cell by its distance from its point; 1 draws only the borders between cells. Phase loops. |

### Colour

| Node | File name | Inputs | What it does |
| --- | --- | --- | --- |
| **Tint** | `tint` | Image, Red, Green, Blue, Alpha | Multiplies Image by a colour. |
| **Hue, saturation, value** | `hsv` | Image, Hue shift, Saturation, Value | Turns the hue by degrees and scales saturation and brightness (0 to 2). |
| **Levels** | `levels` | Image, Black, White, Gamma | Stretches Black to White to the full range, then bends the middle with Gamma. |
| **Brightness and contrast** | `brightnessContrast` | Image, Brightness, Contrast | Adds Brightness and scales the distance from mid grey by Contrast. |
| **Invert** | `invert` | Image, Amount | Swaps light and dark colours; Amount blends from the original. |
| **Threshold** | `threshold` | Image, Level, Softness | Black below Level and white above it, with a soft edge of Softness. |
| **Luma key** | `lumaKey` | Image, Level, Softness, Invert | Makes dark areas transparent; Invert 1 makes bright areas transparent instead. |
| **Chroma key** | `chromaKey` | Image, Red, Green, Blue, Tolerance, Softness | Makes the key colour transparent (green by default). Tolerance is how far a colour may differ and still go; Softness feathers it. |
| **Gradient map** | `gradientMap` | Image, A, B | Replaces Image by a blend from A (where it is dark) to B (where it is bright), keeping its transparency. |

### Distort and repeat

| Node | File name | Inputs | What it does |
| --- | --- | --- | --- |
| **Transform** | `transform` | Image, X, Y, Scale, Rotation | Moves, scales and turns Image. |
| **Instances** | `instances` | Image, Columns, Rows | Repeats a whole copy of Image in each cell of a grid. |
| **Tile** | `tile` | Image, Columns, Rows, Offset X, Offset Y, Mirror | Repeats Image across a grid. The offsets scroll it (1 is a whole tile); Mirror 1 flips every other tile so the edges meet. |
| **Mirror** | `mirror` | Image, Axis | Reflects half of Image onto the other: Horizontal copies the left half to the right, Vertical the top half to the bottom, Both does both. |
| **Kaleidoscope** | `kaleidoscope` | Image, Segments, Rotation | Folds Image round the centre into 2 to 32 mirrored wedges. Only the part of Image near the right of the centre feeds the wedges. |
| **Polar** | `polar` | Image, Rotation | Wraps Image round the centre: its left-to-right axis becomes the angle and its top-to-bottom axis the distance from the centre. |
| **Displace** | `displace` | Image, Map, Amount, Angle | Shifts Image along Angle by the brightness of Map: none at mid grey, Amount (a share of the picture) at white and the opposite way at black. A transparent Map shifts nothing. |

### Compose

| Node | File name | Inputs | What it does |
| --- | --- | --- | --- |
| **Composite** | `over` | A, B | A in front of B, by their transparency. |
| **Mix** | `mix` | A, B, Amount | A blend from A to B. |
| **Blend** | `blend` | Top, Base, Mode, Amount | Blends Top onto Base with one of the layer blend modes (Alpha to Luminosity), exactly as a layer would, at Amount. See the [blend modes](./vj-blend-modes.md). |
| **Shader** | `shader` | Source, A to H | Draws each pixel with your own WGSL `shade` function. Source is optional; A to H are numbers the code reads. See [Shader code](#shader-code). |

### Filters

Filters are not part of the mixer's graph: use them in generators and effects. A graph can use up to 8 (see [Filters and feedback](#filters-and-feedback)). Image must be connected.

| Node | File name | Inputs | What it does |
| --- | --- | --- | --- |
| **Blur** | `blur` | Image, Radius | A Gaussian blur. Radius is a percentage of the picture height, 0 to 10, and 0 leaves Image as it is. |
| **Bloom** | `bloom` | Image, Threshold, Radius, Intensity | Adds back a glow of what is brighter than Threshold (on the scale of the colour steps), blurred over Radius (a percentage of the height, 0 to 10) and Intensity times as strong. |
| **Edge detect** | `edges` | Image, Strength | Draws the outlines of Image as white light on transparent: a Sobel filter over its brightness and its transparency. Strength 1 is full white at a hard edge; up to 4 brings out faint ones. Tint or Gradient map the result to colour it. |
| **Sharpen** | `sharpen` | Image, Amount | Adds the difference between Image and a one-pixel blur of it, Amount times. 0 leaves Image as it is. |

### Feedback and trails

These two remember what they drew in the frame before. See [Filters and feedback](#filters-and-feedback) for when that memory starts again. Image must be connected.

| Node | File name | Inputs | What it does |
| --- | --- | --- | --- |
| **Feedback** | `feedback` | Image, Amount, Zoom, Rotation, Offset X, Offset Y | Draws Image over the frame before, which is made larger by Zoom, turned by Rotation and moved by the offsets, and fades by Amount. Amount is the share kept every 60th of a second, Zoom the times larger the old frame is drawn in that time, Rotation is in degrees a second and the offsets in frames a second, right and down. Tunnels and spirals: give Image some transparency, or the old frame is hidden by it. |
| **Trails** | `trails` | Image, Decay | Keeps the brighter of Image and the frame before, faded by Decay (the share kept every 60th of a second): the trails of whatever moves. |

### Inputs

| Node | File name | Inputs | What it does |
| --- | --- | --- | --- |
| **Input A** | `inputA` | – | In an effect, the image coming in; in a mixer, what the layers below show. |
| **Input B** | `inputB` | – | In a mixer, the layer being blended in. |
| **Media** | `media` | Speed, Offset, Opacity | A video, image or SVG of the project, fitted into the output. Generator graphs only. See [Media in graphs](#media-in-graphs). |
| **Live input** | `liveInput` | Opacity | The newest picture of a camera or capture card. Generator graphs only. |
| **Text** | `text` | Opacity | A block of text. Generator graphs only. |

## Make a circle generator

1. Choose the **Generator** template, click **New graph** and enter a name, such as **Green Circle**.
2. Add **Circle**. Click **Solid color → Graph output**, then **Circle → Image**.
3. Select **Circle** and set **Radius** to `0.35`. Click **Use as graph output**. Leave the solid color's inputs at their defaults, or select it and change its red, green and blue values.
4. Enter `8` in **New clip duration (s)**. The preview should show a coloured circle against a dark background.
5. Click **Apply graph**. In the main VJ window, find **Green Circle** under **Generators → Graph generators**, drag it onto an empty cell and launch the clip.

## Customize a built-in preset

1. Under **Built-in presets** in the Graph editor, choose **Line Weave** and click **Edit a copy**. The draft opens with **(copy)** in its name.
2. Select **Instances** and change **Columns** from `16` to `8` to double the spacing between lines. Check the result in the preview.
3. Rename the draft and click **Apply graph**. Both the built-in and your new generator are available under **Generators → Graph generators**. Drag your version to a cell to use it.

Try **Chromatic Drift** to experiment with colour. Its four **Solid color** nodes feed two **Gradient** nodes. Change a colour to see it immediately in the blend. The [generator reference](./vj-generators.md#graph-graph) lists all fifteen built-in presets.

## Importing ISF shaders

**Import graph…** also opens an [Interactive Shader Format](https://isf.video/) file: `.fs`, `.frag` or `.isf`. Xhape reads its header, turns its GLSL into WGSL and opens a draft of one **Shader** node. A shader with an image input becomes an **Effect** graph, with **Input A** wired to **Source**; any other becomes a **Generator**. Each input of the file becomes an exposed control with its label, range and default. Apply the draft to keep it.

| ISF input | Becomes |
| --- | --- |
| `float` | A number control from `MIN` to `MAX` (0 to 1 when they are absent), one number of the node. |
| `bool` | A toggle. |
| `long` | A whole number from the smallest to the largest of its `VALUES` (the labels are not kept). |
| `color` | Four numbers, red to alpha, from 0 to 1. |
| `point2D` | Two numbers, X and Y. |
| `image` | The **Source** image. Only one is allowed. |

`TIME`, `RENDERSIZE`, `isf_FragNormCoord`, `gl_FragCoord` and `IMG_PIXEL`, `IMG_NORM_PIXEL`, `IMG_THIS_PIXEL`, `IMG_THIS_NORM_PIXEL` and `IMG_SIZE` work as in ISF, with the origin at the bottom left. `TIMEDELTA` is 0 and `FRAMEINDEX` counts 60 a second.

Xhape refuses, with a message that says why: more than one pass in `PASSES`, `PERSISTENT` buffers, `audio` and `audioFFT` inputs, more than one image input, any other input type, inputs that need more than 8 numbers in all (a `color` takes 4 and a `point2D` 2), and GLSL that does not compile. A file is limited to 256 KB. The imported code is ordinary Shader code, so you can edit it; its loops are bounded like any Shader node's (see [Shader safety](#shader-safety)).

## Undo, save and share

- The editor has its own draft history. Use **Undo** and **Redo**, or **Ctrl+Z** and **Ctrl+Shift+Z**. On macOS, use **Command** in place of **Ctrl**. The main VJ window's history records applied project changes.
- **Apply graph** adds or updates the graph in the open project. To keep it on disk, save the VJ project from the main window.
- **Export graph…** writes the current valid graph, including draft edits, to a `.xhapegraph` file. **Import graph…** opens that file as a new draft. Apply it to add a separate graph to the current project.
- Subgraphs are part of the graph and go with it. Macros are part of the project: **Apply graph** keeps them, and **Update macro** changes every graph that has a copy (undo it from the main window's history).
