import type { MessageKey, Translate } from "../i18n";

export const nodeLabel = (t: Translate, kind: string) => t(`graph.node.${kind}` as MessageKey);
export const inputLabel = (t: Translate, name: string) => t(`graph.input.${name}` as MessageKey);
/** A choice's option: a Blend node's are the layer blends, which have their own names. */
export const optionLabel = (t: Translate, kind: string, option: string) =>
  t((kind === "blend" ? `vj.blend.${option}` : `graph.option.${option}`) as MessageKey);
export const categoryLabel = (t: Translate, category: string) => t(`graph.category.${category}` as MessageKey);
