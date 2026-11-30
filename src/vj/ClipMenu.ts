// The right-click menus of a grid cell, in the order Resolume Arena has them. They only forward the choice: the
// backend does the cutting, pasting and duplicating.

import type { Translate } from "../i18n/messages";
import { revealMedia } from "../media/actions";
import { focusMedia } from "../media/store";
import type { VideoAsset, VjClip, VjLayer, VjTrigger } from "../project/types";
import { VIDEO_FITS } from "../project/types";
import type { MenuItem } from "../state/ui";
import { clearClip, copyClip, cutClip, pasteAt, useClipboard } from "./clipboard";
import { acceleratorOf } from "./shortcuts";
import { edit, selectClip } from "./store";

const TRIGGERS: VjTrigger[] = ["normal", "piano"];

const pasteItem = (t: Translate, layer: string, column: string): MenuItem => ({
  label: t("vj.clip.paste"),
  shortcut: acceleratorOf("pasteClip"),
  disabled: useClipboard.getState().clip === null,
  run: () => pasteAt(layer, column),
});

/** What an empty cell offers. */
export const slotMenu = (t: Translate, layer: string, column: string): MenuItem[] => [pasteItem(t, layer, column)];

/** What a clip's cell offers; `rename` opens the name field of its strip, `offline` is a video whose file is gone. */
export function clipItems(
  t: Translate,
  { clip, layer, column, videos, offline, rename }: { clip: VjClip; layer: VjLayer; column: string; videos: VideoAsset[]; offline: boolean; rename: () => void },
): MenuItem[] {
  const path = clip.asset && !offline ? videos.find((video) => video.id === clip.asset)?.link?.path : undefined;
  const media: MenuItem[] = [
    ...(clip.asset ? [{ label: t("vj.clip.showInMedia"), run: () => focusMedia(clip.asset as string) }] : []),
    ...(path ? [{ label: t("media.reveal"), run: () => revealMedia(path) }] : []),
  ];
  return [
    { label: t("vj.clip.cut"), shortcut: acceleratorOf("cutClip"), run: () => cutClip(clip) },
    { label: t("vj.clip.copy"), shortcut: acceleratorOf("copyClip"), run: () => copyClip(clip) },
    pasteItem(t, layer.id, column),
    { label: t("vj.clip.duplicate"), run: () => void edit({ op: "duplicateClip", clip: clip.id }) },
    { label: t("vj.clip.rename"), run: rename },
    { label: t("vj.clip.clear"), shortcut: acceleratorOf("clearClip"), run: () => clearClip(clip) },
    "-",
    {
      label: t("vj.clip.triggerStyle"),
      submenu: TRIGGERS.map((trigger) => ({
        label: t(`vj.trigger.${trigger}`),
        checked: (clip.trigger ?? "normal") === trigger,
        run: () => void edit({ op: "clipTrigger", clip: clip.id, trigger }),
      })),
    },
    {
      label: t("vj.clip.resize"),
      submenu: VIDEO_FITS.map((fit) => ({
        label: t(`videoClip.fit.${fit}`),
        checked: (clip.fit ?? "fit") === fit,
        run: () => void edit({ op: "clipFit", clip: clip.id, fit }),
      })),
    },
    ...(media.length > 0 ? (["-", ...media] as MenuItem[]) : []),
    "-",
    { label: t("vj.clip.properties"), run: () => selectClip(clip.id, layer.id) },
  ];
}
