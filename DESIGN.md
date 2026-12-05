---
name: Xhape
description: A calibrated instrument screen for building timecode tracks; matte faceplate, etched graticule, phosphor traces.
colors:
  panel: "oklch(0.255 0.014 250)"
  panel-hi: "oklch(0.31 0.015 250)"
  panel-lo: "oklch(0.2 0.013 250)"
  rule: "oklch(0.36 0.015 250)"
  rule-strong: "oklch(0.46 0.018 250)"
  lamp-off: "oklch(0.34 0.012 250)"
  screen: "oklch(0.175 0.024 205)"
  graticule-minor: "oklch(0.255 0.032 205)"
  graticule-major: "oklch(0.36 0.05 205)"
  ghost: "oklch(0.235 0.03 205)"
  ink: "oklch(0.93 0.012 85)"
  ink-dim: "oklch(0.76 0.016 85)"
  ink-faint: "oklch(0.6 0.016 85)"
  phosphor: "oklch(0.87 0.17 128)"
  phosphor-dim: "oklch(0.6 0.12 128)"
  amber: "oklch(0.82 0.15 78)"
  amber-dim: "oklch(0.58 0.11 78)"
  signal: "oklch(0.7 0.2 32)"
typography:
  legend:
    fontFamily: "system-ui, -apple-system, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif"
    fontSize: "11px"
    fontWeight: 600
    lineHeight: 1.4
    letterSpacing: "0.14em"
  key:
    fontFamily: "system-ui, -apple-system, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif"
    fontSize: "10px"
    fontWeight: 600
    letterSpacing: "0.1em"
  body:
    fontFamily: "system-ui, -apple-system, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif"
    fontSize: "13px"
    fontWeight: 400
    lineHeight: 1.4
  title:
    fontFamily: "system-ui, -apple-system, 'Segoe UI', Roboto, 'Helvetica Neue', Arial, sans-serif"
    fontSize: "15px"
    fontWeight: 700
  measure:
    fontFamily: "ui-monospace, 'SF Mono', 'Cascadia Mono', 'Roboto Mono', Menlo, Consolas, monospace"
    fontSize: "12px"
    fontWeight: 400
    fontFeature: "'tnum'"
rounded:
  control: "2px"
spacing:
  xs: "4px"
  sm: "8px"
  md: "12px"
  lg: "16px"
  xl: "24px"
  header-w: "248px"
  inspector-w: "300px"
components:
  key:
    backgroundColor: "{colors.panel-hi}"
    textColor: "{colors.ink}"
    typography: "{typography.key}"
    rounded: "{rounded.control}"
    height: "56px"
    width: "76px"
  key-pressed:
    backgroundColor: "{colors.panel-lo}"
  button:
    backgroundColor: "{colors.panel-hi}"
    textColor: "{colors.ink}"
    rounded: "{rounded.control}"
    height: "32px"
    padding: "0 12px"
  button-primary:
    backgroundColor: "{colors.phosphor}"
    textColor: "{colors.panel-lo}"
    rounded: "{rounded.control}"
    height: "32px"
    padding: "0 12px"
  button-danger:
    backgroundColor: "transparent"
    textColor: "{colors.ink}"
    rounded: "{rounded.control}"
    height: "32px"
  field:
    backgroundColor: "{colors.screen}"
    textColor: "{colors.ink}"
    rounded: "{rounded.control}"
    height: "32px"
    padding: "0 8px"
  tab-selected:
    backgroundColor: "{colors.panel-lo}"
    textColor: "{colors.ink}"
    typography: "{typography.key}"
    height: "42px"
  clip:
    backgroundColor: "{colors.screen}"
    textColor: "{colors.phosphor}"
  cue-chip:
    backgroundColor: "{colors.screen}"
    textColor: "{colors.ink}"
    padding: "2px 10px 2px 8px"
  inspector-rail:
    backgroundColor: "{colors.panel}"
    textColor: "{colors.ink-dim}"
    width: "40px"
  swatch:
    rounded: "0px"
    height: "24px"
    width: "24px"
  fader:
    backgroundColor: "{colors.screen}"
    textColor: "{colors.ink-dim}"
    height: "16px"
  level-meter:
    backgroundColor: "{colors.screen}"
    textColor: "{colors.ink-dim}"
    height: "10px"
---

# Design System: Xhape

## Overview

**Creative North Star: "The Bench Instrument"**

The public name is **Xhape**, written with that casing. The projected X (a heavy phosphor X corner-pinned onto a skewed quad, the quad outlined in dim phosphor with a square ink handle on each corner) and the Xhape wordmark form the app's brand mark, with an 8px gap and 13px bold system lettering at 0.16em tracking. The launcher uses 22px lettering and a 12px gap. The symbol is decorative beside the readable name; an interactive mark keeps the translated About label. The app icon is the same symbol on a screen-coloured rounded square.

### Launcher

The 440x260 startup window is a scope screen warming up. Its ground is `screen` etched with a 40px graticule and a `grat-major` centre line; under it, two layers of soft radial fields in the signal colours (phosphor, phosphor-dim, amber, teal; never vermilion) drift and turn slowly (14s and 21s, alternating), and a 2px phosphor trace sweeps left to right every 2.4s while the checks run, fading out once they finish. This is the one sanctioned exception to the No Glow Rule: it lives only here, behind the content, and animates only transform and opacity. The readout keeps its recessed screen and a strong rule so it reads over the fields. Under reduced motion the fields stand still and the sweep is not drawn.

### About

A 380px dialog opened from the brand mark or Help > About Xhape. A centred nameplate (40px symbol, 20px Xhape inside the heading, a one-line tagline, the version in a 1px-ruled measure-face chip and the developer) sits over a recessed Updates panel and a row of quiet text links (Documentation, GitHub, Report a problem). The Updates panel reads like an output row: a 10px lamp and a status sentence. Off while idle, blinking amber while checking (steady under reduced motion), phosphor when up to date, amber when a version is available or installing, vermilion on a fault, with the raw error below in the measure face. It checks once when the dialog opens. A found version offers a primary "Install X and restart" spanning the row and "What's new" (the GitHub Release); installing shows a thin indeterminate bar; a failed install offers to try that version again. Without the desktop shell the panel says updates live in the desktop app and its controls are disabled.

The app is an oscilloscope-style faceplate, not a dashboard. A matte charcoal-blue panel carries silkscreened legends, square engraved keys and small state lamps; set into it is a deep teal-black screen etched with a graticule, on which time is read off a ruler and clips and cues are drawn as phosphor and amber traces. The scene is a booth or a stage, so the system is dark by commitment: there is no light theme and none should be added.

Time comes first. The timecode is a 5x7 dot-matrix readout at the top left of the faceplate, transport keys sit in the centre, output lamps at the right. Below, a ruler over graticule lanes with track legends on the left, and an inspector on the right. It is Operate mode: dense, measurable, quiet until something is live.

The system refuses the web-dashboard card layout and the grey DAW slab. There is no glow and there are no rounded cards. State never rides on colour alone: kind, selection, mute and lamp state each carry a second cue (fill pattern, outline, dash, position, text).

**Key Characteristics:**
- Two grounds only: faceplate (hue 250) and screen (hue 205); everything on the screen is read against the graticule.
- Colour is signal: phosphor reads, amber cues and holds, vermilion means live or fault.
- Squared forms, 2px control radius at most, 1px rules, lamps as squares.
- Dot-matrix digits snapped to whole device pixels.
- Layouts survive longer Spanish text (English default, Spanish shipped, no hard-coded strings).

## Colors

A restrained, near-monochrome faceplate with three signal hues used sparingly and by meaning.

### Primary
- **Phosphor Green** (`phosphor`): the reading colour. Dot-matrix lit pixels, audio clip traces, the ruler cursor and span, selection, caret, active tab underline, primary button fill, "on" lamps.
- **Dim Phosphor** (`phosphor-dim`): clip borders, muted clip text, span-shade edges.

### Secondary
- **Cue Amber** (`amber`): notes (their start line), the standby cue, the paused hold word, run-info warnings. **Dim Amber** (`amber-dim`) outlines note boxes.

### Tertiary
- **Live Vermilion** (`signal`): live and fault state only: the PLAYING word, the playhead while playing, a live key lamp, fault lamps (including the clock lamp reading "Not real time" when the audio device does not keep time), invalid fields and error messages.

### Neutral
- **Faceplate** (`panel`), **Faceplate Raised** (`panel-hi`: keys, buttons, hover chrome), **Faceplate Recessed** (`panel-lo`: menubar, statusbar, pressed keys, ruler row), **Rule** and **Rule Strong** (`rule`, `rule-strong`: 1px and 2px dividers, control borders), **Lamp Off** (`lamp-off`).
- **Screen** (`screen`), **Graticule Minor/Major** (`graticule-minor`, `graticule-major`), **Ghost** (`ghost`: unlit dot-matrix pixels).
- **Ink** (`ink`, warm off-white), **Ink Dim** (`ink-dim`: legends, secondary text), **Ink Faint** (`ink-faint`: hints, hover line).

### Named Rules
**The Live-Only Vermilion Rule.** Vermilion appears only when something is live or faulted. The playhead is ink while stopped and turns vermilion only while playing.

**The Second Cue Rule.** No state is carried by colour alone: audio is a solid waveform and a note is a hatched box; selection is a 2px ink outline; mute is dashed and hollow with a struck name; lamps also print a status word.

## Typography

**UI Font:** the system stack (`system-ui`, with Segoe UI, Roboto, Helvetica Neue, Arial fallbacks).
**Measure Font:** the system monospace stack (`ui-monospace`, SF Mono, Cascadia Mono, Roboto Mono, Menlo, Consolas), tabular numerals, used only for measurement: timecode readouts, ruler labels, zoom value, clip gain, numeric fields.
**Display:** the dot-matrix timecode window (SVG squares, see Components); it is drawn, not a font.

**Character:** plain and legible so the screen, not the type, carries the identity. Legends are small, bold, uppercase and widely tracked, as if printed on the panel.

**Decision on record:** the UI face is deliberately the system stack (Operate mode: the operator works inside it for hours, familiar native rendering is the point). The user accepted it explicitly. The finish review had left "self-host an engraved legend face" open pending that acceptance; it is closed, and can be reopened if the product later wants a printed-legend face.

### Hierarchy
- **Title** (700, 15px): empty-state title, dialog heading.
- **Body** (400/600, 13px, 1.4): track names, fields, lamp rows, inspector headings (700).
- **Status** (400, 12px): status bar, hints, field notes, readout line (uppercase, 0.06em).
- **Legend** (600, 11px, 0.14em, uppercase): section legends with a 1px rule running out of them; field labels use 0.08em; brand is 700 at 0.16em.
- **Key label** (600, 10px, 0.1em, uppercase): transport keys, tab labels (700, 11px).
- **Measure** (400, 11-12px, tabular): ruler labels, zoom value, readout line, gain.

### Named Rules
**The Measurement Only Rule.** Monospace is for things you measure. Names, labels and prose are never monospace.

## Layout

A full-height grid, `min-width: 960px` (minimum window 960x600), body never scrolls: rows are menubar (38px, 34px on short screens), faceplate, work area, statusbar (34px, 28px on short screens). The faceplate is three columns (readout, keys, and the project name over the lamps) with a 32px gap and 12px/24px padding; the OUTPUT legend over the lamps stays in the markup for screen readers only. The work area is the screen (flexible) plus a 300px inspector that collapses to a 40px rail (see Inspector Toggle and Rail). The screen holds a sticky ruler row and sticky 248px track headers; the graticule is a background aligned to the end of the header column, major and minor lines set by timeline scale.

Spacing is a small hand-set rhythm: 4, 6, 8, 10, 12, 14, 16, 24px. Controls are 28px (icon buttons), 26px (menubar buttons, 24px on short screens), 32px (fields and buttons), 42px (tabs, screen bar), 56px (keys, 48px on short screens).

Below 1180px: brand hidden, keys shrink to 70px minimum, lamp columns tighten, and faceplate gap 24px. The dot-matrix cell is 8 CSS pixels on a window at least 1180px wide and taller than 820px, and 6 otherwise. Text truncates with ellipsis rather than wrapping; fixed columns use `ch` or `em` widths so Spanish strings fit.

Up to 1440px wide the inspector is 264px (the rail stays 40px) and the Edit screen bar hides its Tracks legend and the Setlists label (icon only, the name kept as tooltip and accessible name), so it stays on one row at 1366px.

Short screens (height 820px or less, such as 1366x768 laptops): the menubar is 34px, the faceplate has 8px block padding, keys are 48px and the statusbar is 28px. Live uses its compact panels and 34px cue rows. The VJ grid uses clip widths of 80, 104 and 144px (S, M, L), 26px panel headers, a 20px column-number row, 24px dock tabs and monitor footers, and a tighter composition bar.

## Elevation & Depth

Flat and tonal. Depth is conveyed by faceplate tone (recessed `panel-lo`, base `panel`, raised `panel-hi`) and by 1-2px rules, never by blur. The only structural "shadow" is a 1px hard rule under the sticky ruler (`box-shadow: 0 1px 0 rule-strong`), which is a divider drawn as a shadow, not a lift. Keys read as physical by a 4px bottom border that flips to a 4px top border when pressed. The dialog backdrop is a flat 70% dark wash.

### Named Rules
**The No Glow Rule.** Nothing glows, blurs or casts a soft shadow. Phosphor is a flat fill.

## Shapes

Square and engraved. Controls use a 2px radius; keys, lamps, clips, note boxes, the readout window and the dialog are square. Lamps are 10px squares (key lamps 6px). The playhead has a small downward triangle head. Clip and note edges are 1px lines; the readout window is a 2px recessed border with a 1px outer outline. Icons are drawn for the app on a 16px grid, 1.5px stroke, square caps and mitred joins, as SVG.

## Components

### Transport Keys
Square, raised keys (76x56px, 4px bottom edge) with an icon above an uppercase 10px label and a 6px state lamp at top right. Pressed (`aria-pressed`) flips the edge and recesses the fill. Lamp: off = `lamp-off`; on = ink; live tone = vermilion; hold tone = amber. Hover lightens the fill over 120ms.

### Buttons
32px, 2px radius, raised fill. **Primary** is solid phosphor with recessed-dark text. **Danger** is a transparent ground with an ink outline (outlined where neutral buttons are filled). Menubar and icon buttons are transparent until hover (raised fill, rule border); a pressed icon button takes the recessed fill and a dim-ink border. Disabled: 45% opacity, not-allowed cursor.

### Menus
The menubar holds the menu titles on the left and the Edit/Live switch in its centre: a recessed slot with the chosen view raised in it (a phosphor underline in Edit). In Live the whole bar takes a dark vermilion ground with a vermilion bottom rule and the LIVE segment turns solid vermilion, so the show mode is never in doubt; this is the one place vermilion marks a mode rather than the transport. The document name is not in the menubar: it heads the faceplate's right column in 15px body type at 600 weight (the user's text, never uppercase), with the unsaved dot after it. A title opens a dropdown; once one is open, pointing at another opens it, and Left/Right move along the bar. Right click opens a context menu for what is under the pointer (audio clip or track, note, notes track, empty timeline, Live cue, text field); the webview's own menu is never shown. Both are the same flat panel: `panel-hi` ground, 1px strong rule, 2px radius, 30px rows, a 16px check column, optional group headings in 10px uppercase ink-faint (the Track menu names the track its actions apply to, the Timeline menu the active timeline) (a drawn tick marks an "on" item, so state is never colour alone), the shortcut right-aligned in the measure face. The focused or hovered row is recessed (`panel-lo`). A row that leads to a submenu (File > Import) carries a chevron in the shortcut column and opens the submenu flat against its right edge (to the left when the window has no room) while pointed at; Right or Enter opens it from the keyboard and Left returns to the row. Disabled rows dim to 45%, which is how a planned entry such as Import > Video reads. Up, Down, Home, End, Enter, Space and Esc work, and while a menu is open it takes the keyboard from the transport shortcuts.

### Focus
Keyboard focus is a 1px inset line in `ink-dim` (`outline-offset: -1px`) on every control, so it never spills past a border or fights a selection outline. It is not phosphor: phosphor is for reading.

### Window Controls
The native title bar is off (`decorations: false`), so the menubar is the title bar: its text and empty space drag the window (`data-tauri-drag-region`, double-click toggles maximize) and three flat 46px-wide buttons end it, full menubar height and square: minimize, maximize or restore, close. They are transparent in ink-dim until hover (raised fill); close inverts to ink on recessed-dark, never vermilion, because vermilion means live or fault. They exist only inside the desktop app. Closing with unsaved changes asks first, through the same dialog as New and Open.

### Fields
32px, screen-coloured ground, strong rule border, 2px radius. Numeric fields use the measure face. Invalid: vermilion border and a bold vermilion note. Checkboxes are 16px with phosphor accent.

### Tabs
The Preferences dialog's page list is a navigation list folded into five groups: Show (Project, Timeline), Audio (Device, Audio outputs, Metronome, Voice operator), Outputs (Video, LTC, MTC, OSC), Remote control (MIDI, OSC, HTTP) and Application (Graphics, General). A group header is a 28px button in 11px uppercase engraved type with a chevron that turns down when open (`aria-expanded`); its pages sit indented below it. Under a group a page takes its short name (LTC, not LTC outputs), and the page's own heading keeps the full one. Pages are 30px rows, 600 weight, each led by a 6px square lamp that lights phosphor on the open page, which also takes the recessed fill, ink text and bold weight (a second cue besides colour, `aria-current="page"`). A folded group that holds the open page keeps a lit phosphor lamp on its header, so the selection is never lost. Folded groups are remembered between sessions (`localStorage`, failing soft to all open), and a page opened from elsewhere (a faceplate lamp, the show check) unfolds its group. Up and Down walk the focus over what is shown, Home and End jump to the ends, Left folds a group (or goes to its header from a page) and Right unfolds it; Enter or a click opens a page. A page that is planned but not built (Video, and HTTP under Remote control for driving Xhape from a web panel) is dimmed like a disabled control, stays in the list, and prints a square 1px-ruled "Coming soon" tag, so the reason is words and not colour; its tooltip says what it will do, and it cannot be opened.

### Timeline Strip
A project holds several timelines (one per song or block of the show), shown as a strip of tabs in the 42px screen bar of both Edit and Live, between the legend and the controls. A tab is a 6px square lamp and the timeline's name, as in the Preferences page list: the chosen one takes the recessed fill, a 2px phosphor underline, ink text in bold and a lit phosphor lamp (several cues, never colour alone). The name is the user's text, so it is body type at 600 weight, never uppercase or monospace, and truncates with an ellipsis at 22ch (the full name in the tooltip) to survive Spanish. While the show plays, the active tab's lamp turns vermilion (it is on air) and the other tabs dim to 45% with a not-allowed cursor and a tooltip saying why: the backend refuses the change anyway. The strip scrolls sideways (wheel or touchpad, no scrollbar: a bar would eat the 42px) and the chevron button next to the `+` opens the whole list as a menu with the active one ticked, so any timeline is reachable. Arrow keys walk the focus along the tabs and Enter chooses one (arrows do not choose: choosing reopens the output). The tabs reorder by dragging, as the track headers do: past a 4px slop the tab follows the pointer along the strip, a 2px phosphor line marks where it will land, Escape cancels, and the click that ends a drag does not choose the tab; Move left and Move right in the tab's menu and the Timeline menu do the same without a pointer. While the show plays the order is locked, like choosing a timeline: no drag starts and the Move items are disabled. Ctrl+PageUp and Ctrl+PageDown step through the timelines and a Timeline menu holds the same actions; double click or right click on a tab offers Rename (Preferences, Timeline page) and Delete (the confirm dialog, with Cancel focused).

### Inspector Toggle and Rail
A 42px square icon button on the inspector's left edge, at the start of its title row, collapses the sidebar; Ctrl+B (⌘B on macOS) does the same and the tooltip says so. It carries `aria-expanded` and a translated label ("Collapse the inspector" / "Expand the inspector"), and the chevron points the way the edge will move. The inspector holds one page, the selection (project and output settings live in Preferences). Collapsed, it is a 40px rail with a 1px rule on its left, holding only the toggle. The screen takes the freed width, so the ruler, lanes and playhead reflow with no page scroll at the 960px minimum. The state is remembered between sessions (`localStorage`, failing soft to expanded).

### Output Lamps
Rows of a 10px square lamp, uppercase name, status word and a truncating detail. Off = `lamp-off`; on = phosphor; fault = vermilion. The status word is always printed. With several outputs of a kind the row summarises them ("2 outputs", the full list in the tooltip) and shows the worst state, so one missing device reads as Missing. Each row is a button that opens its page of Preferences (Clock opens Audio, LTC and MTC their own list): the lamps are the live state, Preferences is where it changes. Hover raises the row to `panel-hi` with a 1px rule.

### Timecode Readout (signature)
A recessed screen window holding a 5x7 dot-matrix face drawn as SVG squares; lit pixels `phosphor`, unlit `ghost`. The cell is a whole number of device pixels (8 CSS px on a wide and tall window, 6 otherwise, at least 4 device px, gap at least 1 device px) so no pixel blends. A readout line beneath carries the state word (PLAYING vermilion, PAUSED amber, otherwise ink) in measure type.

### Ruler, Lanes, Clips and Cues (signature)
The ruler is SVG ticks and labels over the graticule with a phosphor cursor and span; only the ticks on screen (and a screenful each side) are drawn, so a long show at a deep zoom stays light. Lanes have a centre line and a major-grid bottom rule. An audio clip is a solid phosphor waveform in a dim-phosphor bordered box with a label plate. A note is a 1px amber line at its start with a hatched box beside it holding its first two lines of text; a note with a length is a box as long as it lasts. Selected = 2px ink outline. A clip's name can be typed in place (double-click the label; F2 renames the track) in a flat field that keeps the label's size and weight. A clip's fades are drawn as their real curve (linear, equal power, S-curve or exponential), and its volume envelope as a 1.5px phosphor line over the waveform: flat to both edges, with 8px square points on the selected clip (a drag shows its dB in the measure face; double-click adds or removes a point; the arrow keys move a focused one). A muted track draws clips hollow and dashed, notes dashed and 70% opaque, with the name struck through and a MUTED tag. The playhead is a 2px ink line (vermilion when playing) with a triangle head.

### Track Colour
A track may carry its own colour so many tracks can be told apart. It is picked in the Selection inspector, for the track of the selected clip or note: eight square 24px swatches (teal, cyan, blue, violet, magenta, rose, lime, steel) and a Default button that returns the track to phosphor (audio) or amber (notes). The chosen swatch takes a 2px ink outline and a dark tick, and every swatch has a spoken name, so the choice never rides on colour alone. All eight sit at oklch lightness 0.8, which gives 9.6:1 or more against `screen`, and none is near vermilion. The colour is stored in `project.json` as `#rrggbb`, changes through the undo history, and is applied through `--trace` and `--trace-dim` on the track's header and lane: clip border, tint and waveform, the note line, box border and hatch, and the kind icon in the header. Kind still reads from the fill (solid waveform, hatched box), and a muted track is drawn hollow and dashed in the dim version of its colour.

### Track Headers

Headers use a 28px identity row with a fixed mute button and a second row for the audio destination or track kind. The muted tag sits on the second row so the name keeps its width. Voice order blocks draw their stored audio waveform below the dialogue and status, using the same renderer as audio clips and the backend’s exact source trim offset. Audio and operator tracks are 120px tall with 4px gaps and 8px vertical padding; notes, MIDI and OSC remain 64px with 2px gaps and 4px vertical padding. The audio destination is a recessed 24px button with an output icon, truncating name and inspector chevron. Its tooltip and accessible name include the full destination. Keyboard focus uses the neutral inset rule.

### Fader and Level Meter
Both sit in an audio track's header under the name row, which is why an audio lane is 120px tall. The fader is a recessed rail with a 1px notch at 0 dB and a square ink thumb (phosphor on hover), the value in measure type to its right; range -inf to +6 dB, 1 dB per arrow key, 0.1 with Shift, 6 per Page key, double-click returns to 0 dB. The meter is 24 square segments of 2.5 dB on the screen ground, off = `lamp-off`, lit = phosphor up to -12 dBFS, amber to -3, vermilion above. Flat fills only, no glow, no gradient. The peak-hold marker is one lone lit segment above the bar. A printed scale (-48, -24, -12, 0 with ticks between) sits below, and the accessible value says the level in words, so colour never carries the reading alone. The CLIP lamp is printed text that fills vermilion when the peak reached 0 dBFS and stays until pressed. The bar rises at once and falls at 24 dB/s, the marker holds 1.5 s then falls at 12 dB/s; with reduced motion the bar follows the signal and the marker jumps instead of sliding.

### Status Bar and Dialog
30px recessed bar: informational message left, tabular measurements right. Operation errors appear in one native alert dialog above the current task, with a translated heading, explanation and acknowledgement button. Escape dismisses the current error; distinct pending errors follow one at a time and duplicate pending messages are coalesced. The dialog preserves the underlying task and blocks transport shortcuts. The error and unsaved dialogs are square panels, max 420px, with a flat backdrop.

### Preferences Dialog
Everything that is set up rather than played lives in one modal opened from File > Preferences, Ctrl+, (⌘, on macOS) or a faceplate lamp. A native `<dialog>`, 780x580 (92vw / 88vh at most), square, on the dialog's flat backdrop: a 44px recessed title row with a close button, a 210px page list on the left, in folding groups (see Tabs), the page on the right, and a recessed footer that prints what the output is doing (running device and rate, "Changes apply when playback stops", and any warnings in amber) with Refresh devices at its right end, so a device plugged in late can be picked up from any page. It is modal because setup is rare, holds lists that would crowd the 300px inspector, and the transport keys must not fire behind it; the faceplate keeps the live state in view. Output lists are rows between 1px rules, not cards: a name (LTC 1), a lamp with its status word, a remove button, and below them the device or port select and, for LTC, the channel select. Outputs connect by themselves when a choice is made; a change made while playing waits for stop or pause.

### Audio preferences

Every sound setting lives in the Audio group, each route in exactly one place. Device holds the driver and the two routes every project has, each under its own heading with its note: Programme (plays the project and is the clock LTC and MTC follow) and Edit preview. Audio outputs holds only the project's own named outputs; Programme and Operator are named there with buttons that open the page that sets them (Device, Voice operator) instead of repeating their selects. Metronome keeps its Project block (on, level) over its This computer block (device, channels). Voice operator is split by headings: ElevenLabs account, Voice (the computer's voice, then this project's voice and the button that keeps inherited voices in the project), Audio output (route, test, show check) and Cache. The Project page keeps only the name, the Recovery copy heading with autosave, and the imported legacy routes. LTC, MTC and Metronome open with a one-line intro of what they send. General holds the language.

### Remote control preferences

Remote control is a group of its own in the Preferences list: a MIDI page and an OSC page, each with a switch, its lamp and the lamp's word (Listening, Missing, Off, Error). The MIDI page adds the input port select and a list of assignments between 1px rules: the pad as a controller's manual writes it (`NOTE C2 · CH 1`), an action select and, for the actions that take a number, a monospace number. A new assignment is made by picking an action and pressing Learn, which waits for the next pad (a status line says so, with Cancel beside it). The OSC page prints its fixed addresses in monospace for the user to copy. The choices are saved at once and belong to the machine. HTTP, a web panel to drive Xhape, is listed under the group as Coming soon.

### Snap

The magnet pulls dragged clips, notes, handles, envelope points and the playhead onto the grid, the edges of other clips and notes, the playhead and frame 0 when one is within 8px; either edge of a dragged block can land. The Snap control in the timeline bar is a lamp and a name (on is phosphor, off is `lamp-off`, and the word is always printed) with a chevron that opens a flat menu of what it pulls onto and the grid step (automatic, frame, second, beat, bar). G toggles it; holding Alt during a drag turns it the other way for that drag. While it holds a drag a 1px ink guide line runs the height of the lanes: solid for a grid line, dashed for a clip, note, playhead or origin, so the kind never rides on colour. The guide is never vermilion, because vermilion means live or fault.

### Graphics preferences

The Graphics page of Preferences holds a hardware-acceleration switch and, on Windows, a graphics API list (Automatic, Direct3D 11, Direct3D 12, OpenGL, Vulkan marked experimental). The webview reads them once when it starts, so a choice is saved at once and applied after a restart, which the page offers (asking first about unsaved work, and not while the output plays). `--safe-graphics` or `XHAPE_SAFE_GRAPHICS=1` ignores the saved choice for one run.

## Do's and Don'ts

### Do:
- **Do** keep the product dark-only; scene is booth or stage.
- **Do** use phosphor for reading, amber for cues and hold, vermilion for live and fault only.
- **Do** tell every kind and state apart by a second cue as well as colour (fill pattern, outline, dash, printed word).
- **Do** keep corners square (2px at most) and rules at 1px, 2px for plate edges.
- **Do** keep the dot-matrix cell on whole device pixels.
- **Do** put every user-facing string through i18n (English and Spanish) and test layouts with the longer Spanish text.
- **Do** keep monospace to measurement and tabular numerals on all time values.
- **Do** keep the existing themed selection, caret, neutral focus line, scrollbars and reduced-motion handling on new surfaces.

### Don't:
- **Don't** use rounded cards, soft shadows, blur or glow.
- **Don't** add a light theme.
- **Don't** use vermilion for decoration, emphasis or warnings that are not live or fault.
- **Don't** let colour alone carry kind, selection, mute or lamp state.
- **Don't** set names, labels or prose in monospace.
- **Don't** drift toward a dashboard card grid or a grey DAW slab.

## Open Items

Recorded honestly as unresolved, not as rules:
- The CLIP lamp and the top meter segments use vermilion although the transport is not live: an over-0 dBFS peak is treated as a fault, since the signal exceeded what the device can play. Revisit if vermilion should stay reserved for the transport.
- A clip whose audio has not been read yet shows a placeholder waveform; once its peaks arrive the real one replaces it.
- There is no add-track control; tracks are created by importing audio or pressing M.
- No engraved legend face is shipped; the user accepted the system stack. Reopen only if the product wants a printed-legend face later.
- The seed reference in the contract (`97c645d5`) is the raw key the roll printed, kept as printed.
- Minor build drift: a few component fills repeat token values as literals (key and button hover `oklch(0.35 0.016 250)`, primary hover `oklch(0.92 0.17 128)`, clip tints); run-info warnings use amber outside the cue/hold meaning.

### Project and computer settings

Preferences retain their existing pages and instrument styling. Output pages explicitly label **Project** controls
(signals and levels) and **This computer** controls (devices, channels and latency), with a note that local routing
is shared by projects. Legacy project routes are offered on the Project page through an inline before/after table
and an explicit apply action. Local preference operation errors use the shared error dialog; persistent configuration warnings remain visible in the footer.

General uses a dedicated language listbox with a 20×15 flag and its readable native language name. English uses
the GB flag and Spanish uses ES, bundled from `flag-icons`; flags are decorative and hidden from assistive
technology. The selected control and both options show the flag. The flat menu supports arrows, Home/End,
Enter/Space, Escape and focus return, and closes when focus or a pointer moves outside it. Language changes apply
immediately to every window and persist in the computer preferences.


### Setlists and show operation

Setlists has a dedicated Edit workspace, reached from the timeline toolbar. An ordered list on the
left shows names, end actions, omissions and note indicators; the right inspector edits only the
selected entry. Setlist settings and creation are revealed on request. Lists and properties scroll
independently. The selected setlist and entry survive navigation back to the timeline. Entries open
their source timeline for detailed editing. Existing screen inputs, square boundaries and rule borders
retain the instrument styling; 76px list rows and grouped fields give the task room.
Running-order rows expose the source timeline when aliased, exact transition delay, manual waits,
loops until GO and counted loops from the backend overview. A sticky list toolbar holds Move up,
Move down and Move to for the selection; Alt+Up/Down works from a focused entry row. Ordering
actions wait for the previous edit and refreshed overview rather than acting on stale positions.

Loops and waits use a 28px amber rail below the timeline ruler, separate from audio lanes. Selecting
a control opens its own inspector with timecode fields relative to the timeline origin, explicit
Until GO or counted turns, and explanatory copy. New controls begin at the playhead; the backend
owns their defaults and validation. At narrow desktop widths the timeline toolbar wraps.
The selected loop is bounded across its full range, including a visible end cap. The inspector's
control list prints relative timecode ranges and repeat mode, with persistent guidance explaining
creation at the playhead and execution only in prepared setlists.

A prepared Live has two columns and no page scroll: the show's operation on the left, the cues on the
right. The Live bar (setlist name, voice-order check) spans both. The grid is
`auto minmax(0, 1fr)` rows and `minmax(0, 1fr) clamp(380px, 40%, 520px)` columns, so the cue column keeps
its full height whatever the left column holds. Live without a setlist keeps its stacked layout.

The left column has a fixed head and a scrolling body, and it stays quiet: a panel appears only while it
has something to say. The head holds the current entry (two lines, the full name in the tooltip), then one
line each for its state, loop turn and pending exit, and the next entry and duration in dim ink; GO is the
single saturated block, 64px, its backend-provided label may wrap to two lines, and its Enter shortcut is
in the tooltip and `aria-keyshortcuts` rather than printed on it. Cancel loop exit sits under it. The body
scrolls on its own: route problems only (a route that is ready is not listed), the standby cue and
countdown, playing cues and active notes only while there are any, the entry's operator notes (a box of its
own that scrolls when long), the running order and, last, the Show options disclosure that leaves the
setlist (Stop first). Panels are separated by one 1px rule and carry no legend rule of their own. The running
order is a compact vertical list with numbers, aliases and sources; only Current, Next and Omitted rows print
a status word (passed rows are dimmed, and every row keeps its status for assistive technology); its own
list is capped at 192px. Its caption is a legend like the other panels' (uppercase, tracked), the hint beside it
appears only while a stop is needed, and every Live scroller uses one thin scrollbar so nested lists do not
stack heavy bars. Cues already done or muted dim their track and length along with their name.

The cue sidebar is the cue list in a `sidebar` layout: a fixed Cues bar with the double-click/Enter hint,
and a list that scrolls vertically only. Each cue is a three-line row of at least 72px: number and name
(two lines, then clipped; the full text stays in the DOM and the tooltip), state word with its lamp and the
start timecode, then kind swatch, track and duration. States keep their printed word, lamp shape and
colours. One click focuses a row; double-click or Enter goes to the cue; the context menu, progress fill and
voice-order warnings are unchanged. Loading and an entry with no cues are told inside the sidebar, so GO,
state, notes and running order stay in place. Following the show moves only the cue list (and the running
order moves only its own list), never the surrounding columns, so the entry and GO stay in view.
Existing transport controls retain their meaning.
All added labels ship in English and Spanish. Remote control preferences retain their existing
form layout and add the OSC listen address, TCP switch and feedback explanation.
