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
| **Mixer** | **Input A** passes through the image accumulated so far. **Input B** supplies the layer image being blended in. | Apply the graph, then select **Use for layer blending** in the editor. **Restore standard blending** turns the custom mixer off. |

## Build and preview

1. Use **Add node** to find a node by name. Drag its title to position it on the canvas. Select a node to edit its numeric inputs in the **Inspector**. An empty numeric field uses the default shown in the field.
2. Click a node's **Output**, then click a compatible input on another node. Connect **Image** to **Image** and **Number** to **Number**. To remove a wire, select the receiving node and click **Disconnect** next to the input in the Inspector.
3. Select the image-producing node that should supply the final picture and click **Use as graph output**. The graph needs an image output and connections without loops.
4. The **Preview** updates as you edit the draft. Use **Pause** to hold the picture and **Resume** to continue.

Effects and mixers can use **Sample inputs** or **Current show**. To try the draft with the show, launch a clip and keep a VJ monitor or output open. The preview takes the layers before composition effects and output mapping. An effect previews on the blended image. A mixer previews by blending the actual layers with the draft. The draft affects only the preview until applied.

For generators, **New clip duration (s)** sets the initial length of clips created from that graph. To change the length of an existing clip, use its clip inspector.

The **Colour** picker edits the red, green and blue values of a **Solid color** or **Tint** node when those inputs are unwired. Alpha has its own control.

### Control a graph from the VJ window

Select a node and check **Expose in VJ** beside an unwired numeric input. Give the control a name and choose its **Control type**: a **Number** with a **Minimum** and **Maximum**, or a **Toggle** that is off or on. A new number takes the input's own range, or 0 to 1, widened to twice the value when that is larger. Apply the graph. The control appears in the clip inspector for a generator, in the effect row for an effect, or in the Composition inspector for the active mixer. Type a value or scrub it to change the picture live.

![A Solid color node selected in the Graph editor: the Inspector shows its colour, Red, Green, Blue and Alpha inputs, with Expose in VJ checked for Blue and the control named Blue](./screenshots/graph-editor-expose.jpg)

Each clip or effect that uses the graph keeps its own value of every control, so two clips of one graph can differ. The value in the graph is the control's default: a clip or effect that was never changed shows it, and **Reset** on an effect goes back to it. A value is kept inside the control's range, and a toggle is exactly off or on. Changing the type or range in the Graph editor brings every value into it, and removing a control drops the values, mappings and links that used it.

A graph control behaves like a built-in setting. A number has a **~** button for [modulation](./vj-mode.md#modulation) over the control's range, and in map mode it can be [mapped](./remote-control.md) to a MIDI control or an OSC address and linked to a dashboard knob. A toggle can be mapped and linked too, as a number from 0 to 1 that is on from one half, but it cannot be modulated.

The mixer is one for the whole show, so its controls change the graph itself and are shared by every use of it. Save the VJ project to keep the values on disk. Connecting a wire to an exposed input removes its control.

For patterned images, add **Rings**, **Checkerboard**, **Waves**, **Spiral** or **Tunnel**. Connect image sources to **A** and **B**, then adjust the node's numeric controls to shape the pattern.

### Time, tempo and audio

- **Time** gives elapsed seconds. In a generator clip, it follows the clip's playback position.
- **Tempo** gives the current show BPM. **Beat** gives the running beat position. Connect either to a numeric input, using **Multiply**, **Add** or **Sine** to shape the signal. For example, multiply **Beat** by about `6.2832` and send that to **Sine** for one cycle per beat.
- **Bass**, **Mid**, **Treble** and **Audio level** supply the analysed audio levels. Set the source in **Preferences → Audio analysis** and keep the level meter open while testing. The analysis stays running while the meter is open or a grid parameter has an audio modulation. For example, connect **Bass** through **Multiply** to **Tint → Red** to vary the red channel with the low frequencies. See [Modulation](./vj-mode.md#modulation).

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

Try **Chromatic Drift** to experiment with colour. Its four **Solid color** nodes feed two **Gradient** nodes. Change a colour to see it immediately in the blend. The [generator reference](./vj-generators.md#graph-graph) lists all nine built-in presets.

## Undo, save and share

- The editor has its own draft history. Use **Undo** and **Redo**, or **Ctrl+Z** and **Ctrl+Shift+Z**. On macOS, use **Command** in place of **Ctrl**. The main VJ window's history records applied project changes.
- **Apply graph** adds or updates the graph in the open project. To keep it on disk, save the VJ project from the main window.
- **Export graph…** writes the current valid graph, including draft edits, to a `.xhapegraph` file. **Import graph…** opens that file as a new draft. Apply it to add a separate graph to the current project.
