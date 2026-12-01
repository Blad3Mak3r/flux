import symbol from "../assets/xhape-symbol.svg";
import wordmark from "../assets/xhape-wordmark.svg";
import { useI18n } from "../i18n";

/** The Xhape symbol and wordmark. With `onClick` it is a button. */
export function BrandMark({ onClick }: { onClick?: () => void }) {
  const { t } = useI18n();
  const image = <><img src={symbol} alt="" draggable={false} /><img src={wordmark} alt={t("app.title")} draggable={false} /></>;
  return (
    <p className="brand" data-tauri-drag-region>
      {onClick ? (
        <button type="button" className="brand-button" onClick={onClick} title={t("about.open")}>
          {image}
        </button>
      ) : (
        image
      )}
    </p>
  );
}
