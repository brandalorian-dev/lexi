/** Makes a field for text of several lines as high as its text. */
export function fitField(field: HTMLTextAreaElement): void {
  const pane = field.closest(".pane");
  const top = pane?.scrollTop ?? 0;
  field.style.height = "auto";
  // With its border, which `scrollHeight` leaves out.
  field.style.height = `${field.scrollHeight + field.offsetHeight - field.clientHeight}px`;
  // The pane was shorter for a moment, and may have moved.
  if (pane && pane.scrollTop !== top) pane.scrollTop = top;
}
