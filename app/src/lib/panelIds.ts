// The same details can show twice: in the Information pane and in a tab. So the ids in each
// panel start with something of its own.

import { getContext, setContext } from "svelte";

const PREFIX = Symbol("the start of the ids in a panel");

/** To call once in a panel, for all its parts. */
export function setPanelIds(prefix: string): (name: string) => string {
  setContext(PREFIX, prefix);
  return (name) => `${prefix}-${name}`;
}

/** Makes the ids of a part of a panel. */
export function panelIds(): (name: string) => string {
  const prefix = getContext<string>(PREFIX);
  return (name) => `${prefix}-${name}`;
}
