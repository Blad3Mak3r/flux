import { useState } from "react";
import { CloseIcon } from "../components/icons";
import { useT } from "../i18n";
import { mappable } from "./mapModel";
import { stopLayer } from "./store";

export function EjectButton({ layer = null, canStop, stopping }: {
  layer?: string | null;
  canStop: boolean;
  stopping: boolean;
}) {
  const t = useT();
  const [presses, setPresses] = useState(0);
  const label = t(layer === null ? "vj.stopAll" : stopping ? "vj.layer.ejecting" : "vj.layer.eject");
  return (
    <button type="button" className={`vj-eject vj-stop${presses > 0 ? " pressed" : ""}${stopping ? " stopping" : ""}`}
      {...mappable(layer === null ? { kind: "stopAll" } : { kind: "layerStop", layer })}
      disabled={!canStop} title={label} aria-label={label}
      onClick={async (event) => {
        event.stopPropagation();
        setPresses((count) => count + 1);
        // Give a cut the same visible click feedback as an eject with a fade.
        const flash = new Promise<void>((resolve) => window.setTimeout(resolve, 120));
        await Promise.all([stopLayer(layer), flash]);
        setPresses((count) => count - 1);
      }}>
      <CloseIcon />
    </button>
  );
}
