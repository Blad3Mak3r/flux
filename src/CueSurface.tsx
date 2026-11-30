import { Inspector } from "./components/Inspector";
import { Timeline } from "./components/Timeline";
import { Live } from "./live/Live";
import { ControlEditor } from "./show/ControlEditor";
import { SetlistEditor } from "./show/SetlistEditor";
import { useUi } from "./state/ui";

export default function CueSurface() {
  const docKey = useUi((ui) => ui.docKey);
  const editSurface = useUi((ui) => ui.editSurface);
  const controlEditor = useUi((ui) => ui.controlEditor);
  const view = useUi((ui) => ui.view);

  if (view === "live") return <Live />;
  if (editSurface === "setlists") return <SetlistEditor key={docKey} />;
  return (
    <>
      <Timeline key={docKey} />
      {controlEditor !== null ? <ControlEditor /> : <Inspector />}
    </>
  );
}
