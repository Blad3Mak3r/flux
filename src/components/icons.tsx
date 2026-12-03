import type { ReactNode } from "react";

// Drawn for this app: one 16px grid, 1.5px stroke, square caps, as engraved legends would be.
function Icon({ children }: { children: ReactNode }) {
  return (
    <svg
      className="icon"
      viewBox="0 0 16 16"
      width="16"
      height="16"
      fill="none"
      stroke="currentColor"
      strokeWidth="1.5"
      strokeLinecap="square"
      strokeLinejoin="miter"
      aria-hidden="true"
    >
      {children}
    </svg>
  );
}

export const StarIcon = () => (
  <Icon>
    <path d="m8 1.8 1.9 3.9 4.3.6-3.1 3 .7 4.3L8 11.6l-3.8 2 .7-4.3-3.1-3 4.3-.6Z" />
  </Icon>
);

export const StopIcon = () => (
  <Icon>
    <rect x="3.5" y="3.5" width="9" height="9" fill="currentColor" stroke="none" />
  </Icon>
);

export const PlayIcon = () => (
  <Icon>
    <path d="M4.5 3 L13 8 L4.5 13 Z" fill="currentColor" stroke="none" />
  </Icon>
);

export const PauseIcon = () => (
  <Icon>
    <rect x="3.5" y="3" width="3" height="10" fill="currentColor" stroke="none" />
    <rect x="9.5" y="3" width="3" height="10" fill="currentColor" stroke="none" />
  </Icon>
);

export const WaveIcon = () => (
  <Icon>
    <path d="M1.5 8 H3 M5 4.5 V11.5 M7.5 2.5 V13.5 M10 5.5 V10.5 M12.5 3.5 V12.5 M14.5 8 H15" />
  </Icon>
);

export const NoteIcon = () => (
  <Icon>
    <path d="M3 2.5 H13 V13.5 H3 Z M5.5 5.5 H10.5 M5.5 8 H10.5 M5.5 10.5 H8.5" />
  </Icon>
);

/** A DIN socket: the connector of a MIDI port. */
export const MidiIcon = () => (
  <Icon>
    <circle cx="8" cy="8" r="5.5" />
    <path d="M5 6.5 h0.01 M8 4.8 h0.01 M11 6.5 h0.01" />
  </Icon>
);

/** A frame of film: video. */
export const VideoIcon = () => (
  <Icon>
    <rect x="2.5" y="4" width="11" height="8" rx="1" />
    <path d="M6.5 6.2 L10 8 L6.5 9.8 Z" />
  </Icon>
);

/** A message on a wire: OSC. */
export const OscIcon = () => (
  <Icon>
    <path d="M2 8 H4 L6 3.5 L9 12.5 L11 8 H14" />
  </Icon>
);

/** Light levels: DMX. */
export const DmxIcon = () => (
  <Icon>
    <path d="M3 13 V8 M8 13 V3 M13 13 V10" />
  </Icon>
);

export const MuteIcon = ({ on }: { on: boolean }) => (
  <Icon>
    <path d="M2.5 6 H5 L8.5 3 V13 L5 10 H2.5 Z" fill="currentColor" stroke="none" />
    {on ? <path d="M11 5.5 L15 10.5 M15 5.5 L11 10.5" /> : <path d="M11 5.5 Q13 8 11 10.5" />}
  </Icon>
);

export const ZoomInIcon = () => (
  <Icon>
    <path d="M3 8 H13 M8 3 V13" />
  </Icon>
);

export const ZoomFitIcon = () => (
  <Icon>
    <path d="M2.5 3 V13 M13.5 3 V13 M5.5 8 H10.5 M7 6 L5.5 8 L7 10 M9 6 L10.5 8 L9 10" />
  </Icon>
);

export const ZoomOutIcon = () => (
  <Icon>
    <path d="M3 8 H13" />
  </Icon>
);

export const RefreshIcon = () => (
  <Icon>
    <path d="M13 8 A5 5 0 1 1 11.5 4.5 M13 2.5 V5.5 H10" />
  </Icon>
);

export const TrashIcon = () => (
  <Icon>
    <path d="M3 4.5 H13 M6 4.5 V2.5 H10 V4.5 M4.5 4.5 V13.5 H11.5 V4.5 M7 7 V11 M9 7 V11" />
  </Icon>
);

export const PlusIcon = () => (
  <Icon>
    <path d="M8 3 V13 M3 8 H13" />
  </Icon>
);

export const FolderIcon = () => (
  <Icon>
    <path d="M2.5 4.5 H6.5 L8 6 H13.5 V12.5 H2.5 Z" />
  </Icon>
);

// Window buttons sit on the same 16px grid; the stroke is 1px lighter than the content icons so
// they stay quiet beside the menu text.
export const MinimizeIcon = () => (
  <Icon>
    <path d="M3 8.5 H13" />
  </Icon>
);

export const MaximizeIcon = () => (
  <Icon>
    <rect x="3.5" y="3.5" width="9" height="9" />
  </Icon>
);

export const RestoreIcon = () => (
  <Icon>
    <path d="M5.5 5.5 V3.5 H12.5 V10.5 H10.5" />
    <rect x="3.5" y="5.5" width="7" height="7" />
  </Icon>
);

export const CloseIcon = () => (
  <Icon>
    <path d="M3.5 3.5 L12.5 12.5 M12.5 3.5 L3.5 12.5" />
  </Icon>
);

// Inspector tabs and the collapse toggle.
export const SelectionIcon = () => (
  <Icon>
    <path d="M4 2.5 V12.5 L6.8 9.8 L9 13.5 L10.8 12.6 L8.6 8.9 H12.5 Z" />
  </Icon>
);

export const ProjectIcon = () => (
  <Icon>
    <path d="M2.5 4.5 H13.5 M2.5 8 H13.5 M2.5 11.5 H13.5" />
    <rect x="9" y="3" width="2" height="3" fill="currentColor" stroke="none" />
    <rect x="4.5" y="6.5" width="2" height="3" fill="currentColor" stroke="none" />
    <rect x="9" y="10" width="2" height="3" fill="currentColor" stroke="none" />
  </Icon>
);

export const OutputIcon = () => (
  <Icon>
    <path d="M2.5 8 H5 L6.5 4 L9.5 12 L11 8 H13.5" />
  </Icon>
);

export const ChevronLeftIcon = () => (
  <Icon>
    <path d="M10 3.5 L5.5 8 L10 12.5" />
  </Icon>
);

export const ChevronRightIcon = () => (
  <Icon>
    <path d="M6 3.5 L10.5 8 L6 12.5" />
  </Icon>
);

export const ChevronDownIcon = () => (
  <Icon>
    <path d="M3.5 6 L8 10.5 L12.5 6" />
  </Icon>
);

export const CheckIcon = () => (
  <Icon>
    <path d="M3.5 8.5 L6.5 11.5 L12.5 4.5" />
  </Icon>
);

export const VoiceIcon = () => (
  <Icon>
    <rect x="6" y="1.5" width="4" height="8" rx="2" />
    <path d="M3.5 7.5v.5a4.5 4.5 0 0 0 9 0v-.5M8 12.5v2M5.5 14.5h5" />
  </Icon>
);

export const ArrowUpIcon = () => <Icon><path d="M8 13V3M3.5 7.5L8 3l4.5 4.5" /></Icon>;
export const ArrowDownIcon = () => <Icon><path d="M8 3v10M3.5 8.5L8 13l4.5-4.5" /></Icon>;
export const DuplicateIcon = () => <Icon><path d="M5.5 5.5h7v7h-7zM3.5 10.5v-7h7" /></Icon>;
export const GripIcon = () => (
  <Icon>
    <path d="M6 3.5h.5M9.5 3.5h.5M6 8h.5M9.5 8h.5M6 12.5h.5M9.5 12.5h.5" strokeWidth="2" />
  </Icon>
);
export const LoopIcon = () => <Icon><path d="M12.5 5H5a3 3 0 0 0 0 6h6a3 3 0 0 0 0-6M10 2.5 12.5 5 10 7.5" /></Icon>;
export const ListIcon = () => <Icon><path d="M6 3.5h7M6 8h7M6 12.5h7M2.5 3.5h.5M2.5 8h.5M2.5 12.5h.5" /></Icon>;

export const GlobeIcon = () => (
  <Icon>
    <circle cx="8" cy="8" r="5.5" />
    <path d="M2.5 8h11M8 2.5c-2 2.5-2 8.5 0 11M8 2.5c2 2.5 2 8.5 0 11" />
  </Icon>
);

export const ImportIcon = () => (
  <Icon>
    <path d="M8 2.5v8M5 7.5l3 3 3-3M3 13.5h10" />
  </Icon>
);

export const EyeIcon = () => (
  <Icon>
    <path d="M1.5 8 Q8 1.5 14.5 8 Q8 14.5 1.5 8 Z" />
    <circle cx="8" cy="8" r="2" />
  </Icon>
);

export const EyeOffIcon = () => (
  <Icon>
    <path d="M1.5 8 Q8 1.5 14.5 8 Q8 14.5 1.5 8 Z" opacity="0.45" />
    <path d="M2.5 13.5 L13.5 2.5" />
  </Icon>
);

/** A slice: a rectangle cut out of the picture. */
export const SliceIcon = () => (
  <Icon>
    <path d="M3.5 4.5 H12.5 V11.5 H3.5 Z" />
  </Icon>
);

/** A mask: a free shape. */
export const MaskIcon = () => (
  <Icon>
    <path d="M3 11.5 L5.5 3.5 L12.5 5.5 L11 12.5 Z" strokeDasharray="2 1.5" />
  </Icon>
);

/** A screen: a display on a stand. */
export const ScreenIcon = () => (
  <Icon>
    <path d="M2.5 3.5 H13.5 V10.5 H2.5 Z M6 13.5 H10 M8 10.5 V13.5" />
  </Icon>
);

/** A wave: what drives a setting by itself, as its modulation button. */
export const ModulationIcon = () => (
  <Icon>
    <path d="M1.5 9 C4 2.5 6.5 2.5 8 8 C9.5 13.5 12 13.5 14.5 7" />
  </Icon>
);

/** A bookmark: the presets of an effect or a stack. */
export const PresetIcon = () => <Icon><path d="M4.5 2.5h7v11L8 10.5l-3.5 3z" /></Icon>;

export const GearIcon = () => (
  <Icon>
    <circle cx="8" cy="8" r="2.25" />
    <path d="M8 1.5v2.5M8 12v2.5M1.5 8H4M12 8h2.5M3.4 3.4l1.8 1.8M10.8 10.8l1.8 1.8M3.4 12.6l1.8-1.8M10.8 5.2l1.8-1.8" />
  </Icon>
);
