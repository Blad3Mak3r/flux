# VJ generators

A generator is a clip whose picture Xhape makes itself, with no video file: a solid colour, a strobe, a gradient, colour
bars, noise, a block of text, the outlines of the output's slices, a chaser across them, a live camera or a graph. Generators fill the composition, take part in the grid like any clip (launch, layer
blend, [effects](vj-effects.md), transport) and are stored with the project. See the [VJ mode guide](vj-mode.md) for the
grid and [VJ blend modes](vj-blend-modes.md) for how layers mix.

To use one, open the **Generators** tab of the media browser and drag a generator onto a cell of the grid. Select the
clip to edit its settings in the inspector. Each entry below is headed by the generator's name and its file name in
backticks, `like this`.

| Generator | Draws |
| --- | --- |
| [Solid Color](#solid-color-solid) | One colour over the whole composition. |
| [Strobe](#strobe-strobe) | Flashes of a colour. |
| [Gradient](#gradient-gradient) | A blend from one colour to another. |
| [Color Bars](#color-bars-bars) | The bars of a video test card. |
| [Noise](#noise-noise) | Random snow. |
| [Text Block](#text-block-text) | Lines of text over a clear background. |
| [Outline](#outline-outline) | The outline of the output's slices. |
| [Chaser](#chaser-chaser) | A beat-synced strobe that runs across the output's slices. |
| [Live input](#live-input-liveinput) | A camera or capture card. |
| [Graph](#graph-graph) | The picture made by a generator graph. |

All colours are `#rrggbb`.

## Graph · `graph`

The **Graph generators** section of the Generators tab includes bundled presets and generator graphs saved in the
current project. Drag one into the grid, then launch the clip to run it through the same layer controls, effects and
blends as other sources.

| Preset | Picture | Default loop |
| --- | --- | --- |
| Line Weave | Fine, rotating cyan and pink lines on a transparent background | 16.5 s |
| Chromatic Drift | A field of two shifting gradients | 24 s |
| Radial Rings | Gold and rose rings flowing out from the centre | 8 s |
| Tilted Checkerboard | Peach and claret checks sliding diagonally | 12 s |
| Line Landscape | Teal contour lines drifting below a dusk horizon | 20 s |
| Crossing Waves | Intersecting blue and violet waves | 10 s |
| Spiral Bloom | Pink and lavender arms winding around a dark centre | 14 s |
| Pulse Tunnel | Jade ribs passing through a dark green tunnel | 9 s |
| Geometric Tiles | Repeating amber shapes rotating around mint centres | 16 s |
| Noise Field | Drifting fractal clouds of teal, orchid and coral that sway through the colour wheel | 20 s |
| Voronoi Cells | Cells of indigo and violet with glowing rose and gold borders | 12 s |
| Kaleido Bloom | Coral stars and mint gems folded into an eight-part mandala | 15 s |
| Glow Rings | Neon cyan and magenta rings flowing out from the centre, with a soft glow from a Bloom filter | 8 s |
| Feedback Tunnel | A turning star that flashes on the beat and flies out as a tunnel of its own echoes (a Feedback filter) | 20 s |
| Shader Plasma | A slow plasma of overlapping sine waves in shifting colours, written as one Shader node; its colour shift and scale are controls | 12 s |

In the graph editor, **New clip duration (s)** sets the starting duration of each clip you place from that generator
graph. New custom graphs and older graphs without a duration use 10 seconds. After placement, edit the clip's own
duration in the clip inspector. Changing the graph's default affects future placements.
The bundled graphs complete their animation at the default duration with a full clip region. To retime a copy's
animation, adjust the multipliers connected to Time in the graph and match the clip duration to the new cycle.

The Time node follows the clip's playback position, so a loop runs the animation from the start. Beat, Tempo and audio
nodes read the show clock and audio modulation. Graph pictures are rendered on the GPU. A clip whose project graph was
removed stays in its cell and is marked offline. Its picture returns when that graph is restored.

See the [Graph editor guide](vj-graph-editor.md) to copy presets, edit nodes and preview a graph.

## Solid Color · `solid`

One colour over the whole composition.

| Setting | Range | Default | Does |
| --- | --- | --- | --- |
| Colour | any colour | #ffffff | The colour. |

## Strobe · `strobe`

Flashes of a colour. Between flashes the layer shows nothing, so what is below shows through.

| Setting | Range | Default | Does |
| --- | --- | --- | --- |
| Colour | any colour | #ffffff | The flash colour. |
| Rate | 0.01 to 30 Hz | 8 Hz | Flashes a second. |
| Flash | 0.01 to 1 | 0.5 | How long each flash lasts, as a share of the time between two flashes. |

## Gradient · `gradient`

A blend from one colour to another across the composition.

| Setting | Range | Default | Does |
| --- | --- | --- | --- |
| From | any colour | #000000 | The colour at the start. |
| To | any colour | #ffffff | The colour at the end. |
| Angle | -360 to 360° | 0° | Direction of the gradient. 0 is left to right, 90 is top to bottom. |

## Color Bars · `bars`

The seven bars of a video test card, left to right: white, yellow, cyan, green, magenta, red and blue. It has no
settings.

## Noise · `noise`

Random snow in one colour.

| Setting | Range | Default | Does |
| --- | --- | --- | --- |
| Colour | any colour | #ffffff | The colour of the snow. |
| Rate | 0.01 to 30 Hz | 30 Hz | New snow a second. |

## Text Block · `text`

Lines of text over a transparent background, so what is below shows through, as in Resolume's Text Block.

| Setting | Range | Default | Does |
| --- | --- | --- | --- |
| Text | up to 4000 characters | Text | The text. Enter starts a new line. It is applied when you leave the box or press Ctrl+Enter. |
| Font | any installed family | Inter | The font family. |
| Style | Regular, Bold, Italic, Bold Italic | Bold | The face of the family. |
| Size | 0.01 to 2 | 0.12 | Height of the font as a share of the composition's height. |
| Colour | any colour | #ffffff | The colour of the letters. |
| Opacity | 0 to 1 | 1 | How solid the text is. |
| Align | Left, Center, Right | Center | How the lines sit against each other. |
| Position X | -1 to 2 | 0.5 | Centre of the block, as a share of the composition's width. 0.5 is the middle. |
| Position Y | -1 to 2 | 0.5 | Centre of the block, as a share of the composition's height. |
| Rotation | -360 to 360° | 0° | Turn of the block, clockwise. |
| Spacing X (tracking) | -0.5 to 2 em | 0 | Extra space between letters. |
| Spacing Y (leading) | -0.5 to 2 em | 0 | Extra space between lines. |
| Lines | All, One | All | All shows every line. One shows one line at a time. |
| Line | 1st line onwards | first | With Lines on One, the line shown, or the one the advance starts from. |
| Advance | Off, 1, 2, 4, 8 or 16 beats | Off | With Lines on One, steps to the next line every so many beats of the grid's clock. Off is by hand. |

### Fonts and fallback

- The font and style pickers list what is installed on the machine.
- If the family or the face is missing on the machine that plays the show, the text is drawn in the bundled **Inter**
  (Regular and Bold, Latin), so a text always draws.
- A character the chosen face lacks (Cyrillic, Chinese, Japanese, Korean, symbols, emoji) is drawn with another
  installed face that has it, and failing that with Inter. A character nobody has shows the chosen face's own
  missing-character box.
- Letters are shaped properly: kerning, ligatures and combining marks work. Ligatures are switched off while Spacing X
  is not 0, so spaced letters stay apart.
- Colour emoji are drawn in their own colours, scaled to the size of the text and sitting on its baseline, whatever
  the **Colour** of the block; only **Opacity** fades them. This works with the formats system emoji fonts use: bitmaps
  (Noto Color Emoji, Apple Color Emoji) and layered vector glyphs (`COLR`, as in Segoe UI Emoji; gradients and
  transforms are drawn, the blend modes beyond the Porter-Duff ones fall back to plain layering). A character is
  looked up first in a face that has it in colour. If the machine has no colour emoji font, an emoji a font only has as
  an outline draws in the block's colour, and one nobody has shows the missing-character box.
- Tabs become spaces, and other control characters are dropped.

### Position, rotation and spacing

Position X and Y place the centre of the whole block, so the text can be moved off screen (down to -1 and up to 2 of the
composition). Rotation turns the block about its centre. Spacing X (tracking) and Spacing Y (leading) are counted in
ems, a unit of the font's size, so they scale with Size.

### One line at a time

With **Lines** on **One** a text block shows a single line of its text.

- **Previous** and **Next** buttons step the starting line by hand. Empty lines are skipped and the line numbers wrap
  round. The choice is part of the project (it enters the undo history), so a saved show opens where it was left.
- **Advance** steps to the next line automatically every 1, 2, 4, 8 or 16 beats of the grid's clock, counted from the
  line set by hand. Stepping on the grid's beats rather than on the moment of the launch keeps the changes on the beat.
  It goes round the lines that are not empty.
- A **readout** shows `shown / total` for a playing clip: the line on screen now and how many lines hold text. While the
  clip is not playing it shows the line you have set.

A text block with no text (or only blanks) draws nothing.

## Outline · `outline`

The outline of the slices of the [Advanced Output](video-output.md), over a transparent background, as Resolume's Slice
Outline and Slice Snake. It is drawn at each slice's **input**, the part of the composition the slice takes, so once
the composition goes through the mapping the line lands on the edges of each slice at the output. Hidden slices and the
slices of screens that are off are skipped, and with no slices nothing is drawn.

| Setting | Range | Default | Does |
| --- | --- | --- | --- |
| Colour | `#rrggbb` | white | The colour of the line and the fill. |
| Width | 1 to 200 | 4 | The width of the line, in pixels of the composition. |
| Radius | 0 to 500 | 0 | How round the corners are, in pixels of the composition; 0 is sharp. It is kept to half the short side of each slice. |
| Fill | 0 to 1 | 0 | How solid the inside of each slice is, in the same colour. |
| Length | 0 to 1 | 1 | The fraction of each slice's perimeter drawn. Below 1 the line is a **snake**. |
| Offset | 0 to 1 | 0 | Where along the perimeter the drawn part starts, clockwise from the top left corner; it wraps round. |
| Position | Inside, Center, Outside | Inside | Where the line sits against the edge of the slice. |
| Slices | the project's slices | all | The slices to outline, grouped by screen. None chosen draws all of them. |

Modulate **Offset** with a sawtooth LFO to make the snake chase round each slice. Where slices overlap, the stronger of
their pixels shows. A static outline is drawn once, not on every frame. Slices are made in the Advanced Output.

## Chaser · `chaser`

A beat-synced strobe that runs across the slices of the [Advanced Output](video-output.md), over a transparent
background, as Hybrid Constructs' Chaser for Resolume. Each step lights one slice, filled with the colour at the
slice's **input** (the part of the composition it takes), then the next. It follows the beat clock of the grid, so a
tap or [Ableton Link](vj-mode.md#ableton-link) tempo change moves it. Hidden slices and the slices of screens that are off are
skipped, and with no slices nothing is drawn.

| Setting | Range | Default | Does |
| --- | --- | --- | --- |
| Colour | `#rrggbb` | white | The colour of the lit slices. |
| Beats | 0.0625 to 16 | 1 | The beats a step takes. The step is counted from the beats the grid's clock has counted, as a text block's lines are. |
| Flash | 0.01 to 1 | 0.5 | The part of each step the slice is lit at full. |
| Fade | 0 to 1 | 0 | The part of a step, after the flash, over which the light fades out. 0 is a hard strobe. |
| Echoes | 0 to 8, whole | 0 | How many previous steps stay lit, each dimmer than the one after it. |
| Pattern | Forward, Backward, Ping pong, Random, Odd even, All | Forward | The order the slices are lit in. |
| Order | List, Left to right, Top to bottom | List | How the slices are numbered for the chase. |
| Slices | the project's slices | all | The slices to chase, grouped by screen. None chosen chases all of them. |

Patterns: **Forward** goes through the slices and starts again, **Backward** goes the other way, **Ping pong** goes
there and back, **Random** lights every slice once in a shuffled order, round after round, never the same one twice
in a row, **Odd even** lights the first, third, fifth... slices together and then the second, fourth... and **All**
lights every slice together, a plain strobe through the shape of the slices.

Order **List** is the order of the Advanced Output, screen by screen and slice by slice. **Left to right** and **Top
to bottom** sort by the centre of each slice's input, the other axis breaking ties. Each echo keeps the brightness
`1 - k / (echoes + 1)` of its step `k` back, whatever the flash. Where slices overlap, the brighter shows. Between
flashes, with no echoes, nothing is drawn.

## Live input · `liveInput`

The picture of a camera or a capture card, like a source in Resolume. The clip stores the device by **name**, so the
project finds it again on the same machine, and the picture is stretched to the composition like any generator.

| Setting | Range | Default | Does |
| --- | --- | --- | --- |
| Device | a camera or capture card the system lists | none | The device shown. The **↻** button looks for devices again, for one plugged in after Xhape started. |
| Resolution | Auto, 1280 × 720, 1920 × 1080, 3840 × 2160 | Auto | The picture size asked of the device. |
| Frame rate | Auto, 25, 30, 50, 59.94, 60 | Auto | The frame rate asked of the device. |

- A device that is missing is a normal state, never an error: with no device chosen, or one that is not connected, the
  clip draws **black** and the inspector says "Not connected". Xhape keeps trying to open it, so the picture appears by
  itself when the device is plugged in.
- Xhape opens the device when a clip that uses it plays and closes it when no clip showing it is left. Clips that show the
  same device share it.
- A device that does not offer the Resolution or Frame rate asked is opened as Auto and the inspector says "This device
  doesn't offer that format, using Auto".
- A device another app holds (OBS or the Elgato utility, for example) is **in use**, not missing: the inspector says so, the
  clip stays black, and Xhape keeps trying, so the picture appears once the other app lets go.
- The picture keeps the device's size, scaled down only to fit inside the composition (a 4K card on a 1080p composition is
  shown at 1080p; a 1080p card is never enlarged). The picture follows the device, not the grid's clock, so it is
  live and the clip has no length: it plays until something replaces it, shows no countdown, and has no Duration,
  At the end, region, speed, direction, tempo or cues (the inspector leaves them out).
- The first time, macOS asks to let Xhape use the camera; allow it in System Settings > Privacy & Security > Camera if it
  was refused. Windows lists DirectShow devices, macOS AVFoundation ones and Linux Video4Linux ones (`/dev/video*`).
- It has no numbers to modulate.

### Capture cards

Cards such as the Elgato HD60 S+ / HD60 X and the Cam Link 4K appear as cameras.

- One app at a time: a card can be open in a single program, so close OBS, the Elgato utility or a browser tab that uses it.
- A source with HDCP on (a console, for example) shows black: turn HDCP off at the source.
- Older Elgato models (HD60 without S, HD60 Pro) need Elgato's driver to appear as a DirectShow device on Windows.
- The card's HDMI audio is not captured yet.
- On Windows Xhape raises DirectShow's real-time buffer to stop dropped frames at 1080p60, and every system opens with low
  latency, keeping only the newest picture.

It is stored as `{ "kind": "liveInput", "device": "<name>", "size": "auto", "rate": "auto" }`, where `size` is `auto`,
`1280x720`, `1920x1080` or `3840x2160` and `rate` is `auto`, `25`, `30`, `50`, `59.94` or `60`; a file without them
reads as `auto` (see the
[project format](project-format.md)).

## Duration of generators and stills

A generator, like a still image, has no file with a length, so its clip has a **Duration**, set in the Transport
section of the Clip inspector. It is the length the clip's transport (region, cues, loop, once, tempo) runs over.

| Setting | Range | Default |
| --- | --- | --- |
| Duration | 0.1 s to 1 h (3600 s) | 10 s |

With the clip set to loop, the clip restarts after the Duration (a strobe and noise start their phase over); set to
once, the layer shows nothing after it. The countdown on the cell counts down what is left of it. See
[clip transport](vj-mode.md#clip-transport).

## Modulating generator numbers

The "~" button next to a number drives it with an LFO or the sound (see [modulation](vj-mode.md#modulation)). The
numbers that can be modulated:

| Generator | Modulatable |
| --- | --- |
| Solid Color | none |
| Strobe | Rate, Flash |
| Gradient | Angle |
| Color Bars | none |
| Noise | Rate |
| Text Block | Size, Opacity, Position X, Position Y, Rotation, Spacing X, Spacing Y |
| Outline | Width, Radius, Fill, Length, Offset |
| Chaser | Beats, Flash, Fade, Echoes |

Colours, the text itself, the font, style, alignment, Lines, Line and Advance cannot be modulated. A modulated value
stays within the range of its setting. Moving values are rounded to about a pixel, so a slow value costs nothing; very
fast modulation of Size, Spacing X or Spacing Y makes the text be drawn again at each step and is the most expensive
case.
