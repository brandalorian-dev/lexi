// The right-click menu about the selected items: the same in the tree and on the cards.

import {
  ARCHIVE,
  DELETE,
  EDIT_ABSTRACT,
  isAvailable,
  MOVE_TO,
  NEW_FILE,
  NEW_FOLDER,
  OPEN_ACROSS,
  RENAME,
  RESTORE,
  SHOW_CARDS,
  SORT,
  type Command,
  type CommandContext,
} from "./commands";
import type { MenuItem } from "./menu";

export const menuEntry = (command: Command, context: CommandContext, label = command.label): MenuItem => ({
  name: command.name,
  label,
  keys: command.keys[0],
  disabled: !isAvailable(command, context),
  run: () => command.run(context),
});

export const newEntries = (context: CommandContext): MenuItem[] => [
  menuEntry(NEW_FILE, context, "New file…"),
  menuEntry(NEW_FOLDER, context),
];

/** `where`: on the cards the abstract can be written, and showing them needs no command. */
export function itemEntries(context: CommandContext, where: "tree" | "cards"): MenuItem[][] {
  const entry = (command: Command): MenuItem => menuEntry(command, context);
  return [
    newEntries(context),
    [entry(OPEN_ACROSS), ...(where === "tree" ? [entry(SHOW_CARDS)] : [])],
    [
      ...(where === "cards" ? [entry(EDIT_ABSTRACT)] : []),
      entry(RENAME),
      entry(MOVE_TO),
      entry(isAvailable(RESTORE, context) ? RESTORE : ARCHIVE),
    ],
    [entry(DELETE)],
    [entry(SORT)],
  ];
}
