/** One line of a menu (Menu.svelte). */
export interface MenuItem {
  /** Unique in the menu. */
  readonly name: string;
  readonly label: string;
  /** Its shortcut, as shown to the user. */
  readonly keys?: string | undefined;
  readonly disabled?: boolean;
  /** Set in a list to choose one from: whether it is the one chosen now. */
  readonly checked?: boolean;
  run(): void;
}

export type MenuGroups = ReadonlyArray<readonly MenuItem[]>;
