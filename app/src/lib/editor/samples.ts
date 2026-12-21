// Documents for the input spike's debug panel: a short sample to type in, and
// generated long documents for the budgets in M1_PLAN section 5.2.

export const SAMPLE_MARKDOWN = `---
title: The lighthouse keeper's daughter
---

# The lighthouse keeper's daughter

<!-- center -->
*Part one: the storm*

Mira climbed the last of the hundred and twelve steps before dawn, as she had
every morning since the **storm**.

Below her the sea lay flat and grey. Somewhere past the headland a bell was ringing — once, twice, then nothing.

> "Café au lait," her father had written in the log,\\
> and under it: <u>Ship sighted 🙂. No flag.</u>

***

She read it twice, and then a ~~second~~ third time, and went down to wake [[Tomas]].

- A list the editor keeps but cannot edit yet
- (a raw block)
`;

const WORDS = (
  "the a of and to in was she he it that her his with on at for as had but not they from " +
  "said one all were would there when could into no out up so what then like more over before " +
  "only down little about time after night sea light stone harbour wind lantern window door " +
  "morning road letter keeper storm ship bell headland island cliff shadow voice silence " +
  "remembered waited walked turned looked listened carried opened closed whispered answered " +
  "café naïve fiancée déjà vu"
).split(" ");

/**
 * About `words` words of deterministic prose, in paragraphs of 60 to 180 words
 * separated by blank lines (plain Markdown). The same call always gives the same
 * text, so timings can be compared.
 */
export function generateText(words: number): string {
  let seed = 12345;
  const next = (n: number): number => {
    // A small linear congruential generator; fine for filler text.
    seed = (seed * 1103515245 + 12345) % 2147483648;
    return seed % n;
  };

  const paragraphs: string[] = [];
  let written = 0;
  while (written < words) {
    const length = Math.min(60 + next(121), words - written);
    const parts: string[] = [];
    let sentenceStart = true;
    for (let i = 0; i < length; i++) {
      let word = WORDS[next(WORDS.length)] ?? "word";
      if (sentenceStart) word = word.charAt(0).toUpperCase() + word.slice(1);
      sentenceStart = false;
      if (i === length - 1 || next(12) === 0) {
        word += ".";
        sentenceStart = true;
      } else if (next(9) === 0) {
        word += ",";
      }
      parts.push(word);
    }
    paragraphs.push(parts.join(" "));
    written += length;
  }
  return paragraphs.join("\n\n");
}
