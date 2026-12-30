<script lang="ts">
  // The right-click menu of the page (M2_PLAN section 3.7), from the command table.
  import { CLIPBOARD_COMMANDS, isAvailable, LINK_COMMANDS, SELECT_ALL, type CommandContext } from "./commands";
  import Menu from "./Menu.svelte";

  let { context }: { context: CommandContext } = $props();

  let menu: Menu;

  export function open(x: number, y: number): Promise<void> {
    const groups = [CLIPBOARD_COMMANDS, LINK_COMMANDS, [SELECT_ALL]].map((group) =>
      group.map((command) => ({
        name: command.name,
        label: command.label,
        keys: command.keys[0],
        disabled: !isAvailable(command, context),
        run: () => command.run(context),
      })),
    );
    return menu.open(groups, x, y);
  }
</script>

<Menu bind:this={menu} label="Edit" />
