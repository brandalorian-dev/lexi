//! WebAssembly binding of `lexi-core`, used by the editor view in the Tauri window
//! (M1_PLAN section 3.3).
//!
//! The editor view talks to one [`Editor`] per open document. Offsets are UTF-16
//! code units, as the webview counts them; block ids are numbers; blocks, changes
//! and marks come back as JSON strings. Times are milliseconds from the caller's
//! clock (`performance.now()`), used to group typing into undo steps.

mod convert;
// Public for the fuzz targets only (fuzz/).
#[doc(hidden)]
pub mod fragment;
mod json;
mod session;

use lexi_core::keywords::{Keyword, Role};
use lexi_core::metadata::{Bond, Times};
use lexi_core::{LinkWords, Marks, Rework, Web};
use wasm_bindgen::prelude::{JsError, wasm_bindgen};

use crate::session::Session;

/// What happens to the links to some entries, built entry by entry.
#[wasm_bindgen]
#[derive(Default)]
pub struct LinkRework {
    rework: Rework,
}

#[wasm_bindgen]
impl LinkRework {
    #[wasm_bindgen(constructor)]
    pub fn new() -> LinkRework {
        LinkRework::default()
    }

    /// Links that name one of `targets` and show words in `old` show those in `new`.
    pub fn say(&mut self, targets: Vec<String>, old: Vec<String>, new: Vec<String>) {
        let words = old.into_iter().zip(new).collect();
        self.rework.add(targets, LinkWords::Say(words));
    }

    /// Those that name one of `targets` go, and their words stay.
    pub fn remove(&mut self, targets: Vec<String>) {
        self.rework.add(targets, LinkWords::Remove);
    }
}

/// The words that lead to entries of the Compendium, for all documents of a project.
#[wasm_bindgen]
pub struct Keywords {
    keywords: lexi_core::keywords::Keywords,
}

#[wasm_bindgen]
impl Keywords {
    /// Each word with the number of its entry and its role, by its place in
    /// `lexi_core::keywords::Role`.
    #[wasm_bindgen(constructor)]
    pub fn new(words: Vec<String>, entries: Vec<u32>, roles: Vec<u8>) -> Keywords {
        let words = words.into_iter().zip(entries).zip(roles);
        let words = words.map(|((text, entry), role)| Keyword {
            text,
            entry,
            role: match role {
                0 => Role::InFront,
                1 => Role::Within,
                2 => Role::Name,
                _ => Role::Behind,
            },
        });
        Keywords {
            keywords: lexi_core::keywords::Keywords::new(words),
        }
    }
}

/// Blocks to paste, built piece by piece.
#[wasm_bindgen]
#[derive(Default)]
pub struct Fragment {
    fragment: fragment::Fragment,
}

#[wasm_bindgen]
impl Fragment {
    #[wasm_bindgen(constructor)]
    pub fn new() -> Fragment {
        Fragment::default()
    }

    /// `kind`: "paragraph", "quote", "heading" (with `level` 1–6) or "sceneBreak".
    /// `align`: "left", "center", "right" or "justify".
    #[wasm_bindgen(js_name = startBlock)]
    pub fn start_block(&mut self, kind: &str, level: u8, align: &str) -> Result<(), JsError> {
        js(self.fragment.start_block(kind, level, align))
    }

    /// Gives the block started last a setting, such as "left-indent" and "0.5in". Returns
    /// whether it could be used.
    #[wasm_bindgen(js_name = setSetting)]
    pub fn set_setting(&mut self, name: &str, value: &str) -> bool {
        self.fragment.set_setting(name, value)
    }

    /// Adds text to the block started last.
    #[wasm_bindgen(js_name = addText)]
    pub fn add_text(
        &mut self,
        text: &str,
        bold: bool,
        italic: bool,
        underline: bool,
        strikethrough: bool,
        link: Option<String>,
    ) -> Result<(), JsError> {
        let marks = Marks {
            bold,
            italic,
            underline,
            strikethrough,
            link,
            web: None,
        };
        js(self.fragment.add_text(text, marks))
    }

    /// The text added next leads to a web address, with a title if it is not empty.
    #[wasm_bindgen(js_name = leadToWeb)]
    pub fn lead_to_web(&mut self, address: &str, title: &str) {
        self.fragment.lead_to_web(address, title);
    }

    /// Adds a raw block by its Markdown source.
    #[wasm_bindgen(js_name = addRaw)]
    pub fn add_raw(&mut self, source: &str) {
        self.fragment.add_raw(source);
    }
}

/// The version of the editor engine.
#[wasm_bindgen(js_name = engineVersion)]
pub fn engine_version() -> String {
    lexi_core::version().to_owned()
}

/// An open document with its selection and undo history.
#[wasm_bindgen]
pub struct Editor {
    session: Session,
}

/// Of a kind, and the moments after and until which something holds; empty texts for none.
fn bond_of(texts: Vec<String>) -> Bond {
    let mut texts = texts.into_iter().map(|t| (!t.is_empty()).then_some(t));
    let mut next = || texts.next().flatten();
    let (kind, after, until) = (next(), next(), next());
    Bond {
        kind,
        times: Times { after, until },
    }
}

/// The marks of a link to a file, or to a web address if it is one.
fn leading_to(to: String) -> Marks {
    let is_web = Web::is_address(&to);
    let (link, web) = if is_web {
        (None, Some(fragment::web(&to, "")))
    } else {
        (Some(to), None)
    };
    Marks {
        link,
        web,
        ..Marks::none()
    }
}

fn js(result: session::Result<()>) -> Result<(), JsError> {
    result.map_err(|e| JsError::new(&e))
}

#[wasm_bindgen]
impl Editor {
    /// A document from Markdown (ADR-0010). Any text can be read.
    #[wasm_bindgen(js_name = fromMarkdown)]
    pub fn from_markdown(text: &str) -> Editor {
        Editor {
            session: Session::from_markdown(text),
        }
    }

    /// The document as Markdown: unedited blocks exactly as read, the others in
    /// Lexi's form.
    pub fn markdown(&self) -> String {
        self.session.markdown()
    }

    /// Takes over a title that was changed in the file on disk, from the text `before` to
    /// `after`.
    #[wasm_bindgen(js_name = followTitle)]
    pub fn follow_title(&mut self, before: &str, after: &str) {
        self.session.follow_title(before, after);
    }

    /// Takes over other targets that links have got on disk, in the undo history too: links
    /// to the files `old` name those in `new` now.
    #[wasm_bindgen(js_name = followLinks)]
    pub fn follow_links(&mut self, old: Vec<String>, new: Vec<String>) {
        self.session.follow_links(old, new);
    }

    /// Takes over what has happened on disk to the words of links to some entries, in the undo
    /// history too, and to the names and fields in the header if the texts `before` and `after`
    /// are given. Links to the files `old` name those in `new` then. With `back` the last such
    /// change is taken back.
    #[wasm_bindgen(js_name = followRework)]
    pub fn follow_rework(
        &mut self,
        rework: &LinkRework,
        before: Option<String>,
        after: Option<String>,
        old: Vec<String>,
        new: Vec<String>,
        back: bool,
    ) -> Result<(), JsError> {
        let header = before.as_deref().zip(after.as_deref());
        let rework = rework.rework.clone();
        js(self.session.follow_rework(rework, header, (old, new), back))
    }

    /// The file says `after` now, which Lexi has written. If the document says the same, it is
    /// written like that from now on. Returns whether it does.
    pub fn adopt(&mut self, after: &str) -> bool {
        self.session.adopt(after)
    }

    /// Whether a file that had the text `before` has `after` only because its title and these
    /// links have changed.
    pub fn explains(before: &str, after: &str, old: Vec<String>, new: Vec<String>) -> bool {
        Session::explains(before, after, old, new)
    }

    /// If only the title and the targets of links differ between the texts `before` and
    /// `after` of the file, takes the links over one by one, and returns true.
    #[wasm_bindgen(js_name = takeLinks)]
    pub fn take_links(&mut self, before: &str, after: &str) -> bool {
        self.session.take_links(before, after)
    }

    /// The files that links name, now or in the undo history.
    #[wasm_bindgen(js_name = linkNames)]
    pub fn link_names(&self) -> Vec<String> {
        self.session.link_names()
    }

    /// A document from plain text, one paragraph per non-blank line.
    #[wasm_bindgen(js_name = fromText)]
    pub fn from_text(text: &str) -> Result<Editor, JsError> {
        Session::from_text(text)
            .map(|session| Editor { session })
            .map_err(|e| JsError::new(&e))
    }

    /// All blocks in order, as a JSON array.
    pub fn blocks(&self) -> String {
        self.session.blocks_json()
    }

    /// What changed since the last call, as JSON (see `Session::take_changes_json`).
    #[wasm_bindgen(js_name = takeChanges)]
    pub fn take_changes(&mut self) -> String {
        self.session.take_changes_json()
    }

    /// The style of the file, as JSON (see `json::style`).
    pub fn style(&self) -> String {
        self.session.style_json()
    }

    /// Sets a setting of the style by its name in the YAML header (ADR-0012), from
    /// its text, such as "14pt". Without a value the file follows the defaults.
    #[wasm_bindgen(js_name = setStyle)]
    pub fn set_style(
        &mut self,
        name: &str,
        value: Option<String>,
        now: f64,
    ) -> Result<(), JsError> {
        js(self.session.set_style(name, value.as_deref(), now))
    }

    /// Sets what a setting is where the file does not set it: the project's value, or Lexi's
    /// own without one. No change of the document. Returns whether Lexi can use the value.
    #[wasm_bindgen(js_name = setDefault)]
    pub fn set_default(&mut self, name: &str, value: Option<String>) -> bool {
        self.session.set_default(name, value.as_deref())
    }

    /// The number of words, and of those selected if text is: `[all]` or `[all, selected]`.
    /// As of the last `takeChanges`.
    pub fn words(&self) -> Vec<f64> {
        self.session.words()
    }

    /// Takes every setting of the style out of the file.
    #[wasm_bindgen(js_name = resetStyle)]
    pub fn reset_style(&mut self, now: f64) -> Result<(), JsError> {
        js(self.session.reset_style(now))
    }

    /// What the file says about itself (ADR-0018), as JSON (see `json::metadata`).
    pub fn metadata(&self) -> String {
        self.session.metadata_json()
    }

    /// The files that the links in the text name, each once.
    #[wasm_bindgen(js_name = textLinks)]
    pub fn text_links(&self) -> Vec<String> {
        self.session.text_links()
    }

    /// Sets the abstract; an empty one goes.
    #[wasm_bindgen(js_name = setSummary)]
    pub fn set_summary(&mut self, text: &str, now: f64) -> Result<(), JsError> {
        js(self.session.set_summary(text, now))
    }

    /// Sets the "tags" or the "keywords".
    #[wasm_bindgen(js_name = setWords)]
    pub fn set_words(&mut self, entry: &str, words: Vec<String>, now: f64) -> Result<(), JsError> {
        js(self.session.set_words(entry, words, now))
    }

    /// Sets the names of an entry. `from` has the number that each has now, or -1; an empty
    /// name is that of the file.
    #[wasm_bindgen(js_name = setNames)]
    pub fn set_names(
        &mut self,
        from: Vec<i32>,
        names: Vec<String>,
        kinds: Vec<String>,
        after: Vec<String>,
        until: Vec<String>,
        now: f64,
    ) -> Result<(), JsError> {
        let times = (after, until);
        js(self.session.set_names(&from, names, kinds, times, now))
    }

    /// Says whether a name is underlined in texts, or that this goes by its kind. `at` is its
    /// number, or -1 for the name of the file if that does not stand in the header.
    #[wasm_bindgen(js_name = setUnderline)]
    pub fn set_underline(
        &mut self,
        at: i32,
        underline: Option<bool>,
        now: f64,
    ) -> Result<(), JsError> {
        js(self.session.set_underline(at, underline, now))
    }

    /// Fills in a field of the group `at` in a field; an empty one goes.
    #[wasm_bindgen(js_name = setInGroup)]
    pub fn set_in_group(
        &mut self,
        field: &str,
        at: usize,
        name: &str,
        text: &str,
        now: f64,
    ) -> Result<(), JsError> {
        js(self.session.set_in_group(field, at, name, text, now))
    }

    /// Puts a new group with this field in front of the group `at`, or behind the last one.
    #[wasm_bindgen(js_name = insertGroup)]
    pub fn insert_group(
        &mut self,
        field: &str,
        at: usize,
        name: &str,
        text: &str,
        now: f64,
    ) -> Result<(), JsError> {
        js(self.session.insert_group(field, at, name, text, now))
    }

    #[wasm_bindgen(js_name = dropGroup)]
    pub fn drop_group(&mut self, field: &str, at: usize, now: f64) -> Result<(), JsError> {
        js(self.session.drop_group(field, at, now))
    }

    /// Whether the page lacks one of these headings.
    #[wasm_bindgen(js_name = lacksHeadings)]
    pub fn lacks_headings(&self, levels: &[u8], texts: Vec<String>) -> bool {
        self.session.lacks_headings(levels, &texts)
    }

    /// Adds those that it lacks at its end.
    #[wasm_bindgen(js_name = addHeadings)]
    pub fn add_headings(
        &mut self,
        levels: &[u8],
        texts: Vec<String>,
        now: f64,
    ) -> Result<(), JsError> {
        js(self.session.add_headings(levels, &texts, now))
    }

    /// Sets what a field was until a moment; without a text it goes out of the history.
    #[wasm_bindgen(js_name = setPast)]
    pub fn set_past(
        &mut self,
        until: &str,
        field: &str,
        text: Option<String>,
        now: f64,
    ) -> Result<(), JsError> {
        js(self.session.set_past(until, field, text.as_deref(), now))
    }

    #[wasm_bindgen(js_name = setPastNote)]
    pub fn set_past_note(&mut self, until: &str, note: &str, now: f64) -> Result<(), JsError> {
        js(self.session.set_past_note(until, note, now))
    }

    #[wasm_bindgen(js_name = dropPast)]
    pub fn drop_past(&mut self, until: &str, now: f64) -> Result<(), JsError> {
        js(self.session.drop_past(until, now))
    }

    /// Lets the file take place at one of the moments of the project, or at none.
    #[wasm_bindgen(js_name = setMoment)]
    pub fn set_moment(
        &mut self,
        moment: Option<String>,
        moments: Vec<String>,
        now: f64,
    ) -> Result<(), JsError> {
        js(self.session.set_moment(moment.as_deref(), &moments, now))
    }

    /// Gives a moment another name, as was done in the file on disk. It is no edit.
    #[wasm_bindgen(js_name = followMoment)]
    pub fn follow_moment(&mut self, from: &str, to: &str) {
        self.session.follow_moment(from, to);
    }

    /// Whether a file that had the text `before` has `after` only because its title and the name
    /// of this moment have changed.
    #[wasm_bindgen(js_name = explainsMoment)]
    pub fn explains_moment(before: &str, after: &str, from: &str, to: &str) -> bool {
        Session::explains_moment(before, after, from, to)
    }

    /// Sets the note of the links of one bond that say one of `targets`.
    #[wasm_bindgen(js_name = setNote)]
    pub fn set_note(
        &mut self,
        targets: Vec<String>,
        bond: Vec<String>,
        note: &str,
        now: f64,
    ) -> Result<(), JsError> {
        js(self.session.set_note(&targets, &bond_of(bond), note, now))
    }

    /// Fills in a field of an entry; an empty one goes.
    #[wasm_bindgen(js_name = setField)]
    pub fn set_field(&mut self, name: &str, text: &str, now: f64) -> Result<(), JsError> {
        js(self.session.set_field(name, text, now))
    }

    #[wasm_bindgen(js_name = renameField)]
    pub fn rename_field(&mut self, name: &str, to: &str, now: f64) -> Result<(), JsError> {
        js(self.session.rename_field(name, to, now))
    }

    /// Adds a link to the header, with a kind for a relationship.
    #[wasm_bindgen(js_name = addLink)]
    pub fn add_link(
        &mut self,
        target: &str,
        kind: Option<String>,
        now: f64,
    ) -> Result<(), JsError> {
        js(self.session.add_link(target, kind.as_deref(), now))
    }

    /// Lets the links of one bond that say one of `targets` have the bond `into`; without it
    /// they go. A bond is a kind, and the moments after and until which it holds: empty texts
    /// for none.
    #[wasm_bindgen(js_name = changeLinks)]
    pub fn change_links(
        &mut self,
        targets: Vec<String>,
        bond: Vec<String>,
        into: Option<Vec<String>>,
        now: f64,
    ) -> Result<(), JsError> {
        let (bond, into) = (bond_of(bond), into.map(bond_of));
        js(self
            .session
            .change_links(&targets, &bond, into.as_ref(), now))
    }

    /// `[anchorBlock, anchorOffset, headBlock, headOffset]`.
    pub fn selection(&self) -> Vec<f64> {
        self.session.selection().to_vec()
    }

    #[wasm_bindgen(js_name = setSelection)]
    pub fn set_selection(
        &mut self,
        anchor_block: f64,
        anchor_offset: f64,
        head_block: f64,
        head_offset: f64,
    ) -> Result<(), JsError> {
        js(self
            .session
            .set_selection(anchor_block, anchor_offset, head_block, head_offset))
    }

    #[wasm_bindgen(js_name = insertText)]
    pub fn insert_text(&mut self, text: &str, now: f64) -> Result<(), JsError> {
        js(self.session.insert_text(text, now))
    }

    /// Types with the typing aids.
    #[wasm_bindgen(js_name = typeText)]
    pub fn type_text(&mut self, text: &str, now: f64) -> Result<(), JsError> {
        js(self.session.type_text(text, now))
    }

    /// All matches of a text, as `[block, start, end, block, start, end, …]`.
    pub fn find(&self, text: &str, match_case: bool, whole_words: bool) -> Vec<f64> {
        self.session.find(text, match_case, whole_words, None)
    }

    /// The matches in one block, in the same form.
    #[wasm_bindgen(js_name = findIn)]
    pub fn find_in(&self, block: f64, text: &str, match_case: bool, whole_words: bool) -> Vec<f64> {
        self.session
            .find(text, match_case, whole_words, Some(block))
    }

    /// The mentions of entries in one block, as `[start, end, count, entry, entry, …, start, …]`.
    /// `own` is the entry that the document is, whose names do not count.
    #[wasm_bindgen(js_name = mentionsIn)]
    pub fn mentions_in(&self, block: f64, keywords: &Keywords, own: Option<u32>) -> Vec<f64> {
        self.session.mentions_in(block, &keywords.keywords, own)
    }

    /// Replaces the text between two offsets of a block, which must be a match. `aids`
    /// improves the new text as typing does.
    #[wasm_bindgen(js_name = replaceMatch)]
    pub fn replace_match(
        &mut self,
        block: f64,
        start: f64,
        end: f64,
        with: &str,
        aids: bool,
        now: f64,
    ) -> Result<(), JsError> {
        js(self
            .session
            .replace_match(block, start, end, with, aids, now))
    }

    /// Replaces every match and returns how many changed.
    #[wasm_bindgen(js_name = replaceAll)]
    pub fn replace_all(
        &mut self,
        text: &str,
        match_case: bool,
        whole_words: bool,
        with: &str,
        aids: bool,
        now: f64,
    ) -> Result<usize, JsError> {
        self.session
            .replace_all(text, match_case, whole_words, with, aids, now)
            .map_err(|e| JsError::new(&e))
    }

    #[wasm_bindgen(js_name = pasteText)]
    pub fn paste_text(&mut self, text: &str, now: f64) -> Result<(), JsError> {
        js(self.session.paste_text(text, now))
    }

    #[wasm_bindgen(js_name = pasteBlocks)]
    pub fn paste_blocks(&mut self, fragment: &Fragment, now: f64) -> Result<(), JsError> {
        js(self.session.paste_blocks(fragment.fragment.blocks(), now))
    }

    #[wasm_bindgen(js_name = splitBlock)]
    pub fn split_block(&mut self, now: f64) -> Result<(), JsError> {
        js(self.session.split_block(now))
    }

    #[wasm_bindgen(js_name = insertLineBreak)]
    pub fn insert_line_break(&mut self, now: f64) -> Result<(), JsError> {
        js(self.session.insert_line_break(now))
    }

    #[wasm_bindgen(js_name = insertParagraphBefore)]
    pub fn insert_paragraph_before(&mut self, now: f64) -> Result<(), JsError> {
        js(self.session.insert_paragraph_before(now))
    }

    #[wasm_bindgen(js_name = insertSceneBreak)]
    pub fn insert_scene_break(&mut self, now: f64) -> Result<(), JsError> {
        js(self.session.insert_scene_break(now))
    }

    #[wasm_bindgen(js_name = deleteBackward)]
    pub fn delete_backward(&mut self, now: f64) -> Result<(), JsError> {
        js(self.session.delete_backward(now))
    }

    #[wasm_bindgen(js_name = deleteForward)]
    pub fn delete_forward(&mut self, now: f64) -> Result<(), JsError> {
        js(self.session.delete_forward(now))
    }

    #[wasm_bindgen(js_name = deleteSelection)]
    pub fn delete_selection(&mut self, now: f64) -> Result<(), JsError> {
        js(self.session.delete_selection(now))
    }

    /// `mark`: "bold", "italic", "underline" or "strikethrough".
    #[wasm_bindgen(js_name = toggleMark)]
    pub fn toggle_mark(&mut self, mark: &str, now: f64) -> Result<(), JsError> {
        js(self.session.toggle_mark(mark, now))
    }

    /// The link at a place in the text, or the one that ends there, as JSON (see
    /// `json::link`).
    #[wasm_bindgen(js_name = linkAt)]
    pub fn link_at(&self, block: f64, offset: f64) -> Result<String, JsError> {
        self.session
            .link_at_json(block, offset)
            .map_err(|e| JsError::new(&e))
    }

    /// The first link that the selection touches, or the one at the caret.
    #[wasm_bindgen(js_name = selectedLink)]
    pub fn selected_link(&self) -> String {
        self.session.selected_link_json()
    }

    /// Puts a link to a file, or to a web address, that shows `words` in the place of the text
    /// between two offsets of a block. `to` is the target or the address.
    #[wasm_bindgen(js_name = insertLink)]
    pub fn insert_link(
        &mut self,
        block: f64,
        start: f64,
        end: f64,
        to: String,
        words: &str,
        now: f64,
    ) -> Result<(), JsError> {
        let to = leading_to(to);
        js(self
            .session
            .insert_link(block, (start, end), &to, words, now))
    }

    /// Lets the selected text be a link to a file, or to a web address.
    #[wasm_bindgen(js_name = linkSelection)]
    pub fn link_selection(&mut self, to: String, now: f64) -> Result<(), JsError> {
        js(self.session.link_selection(&leading_to(to), now))
    }

    /// Takes away the links that the selection touches, or the one at the caret. Their words
    /// stay.
    #[wasm_bindgen(js_name = removeLinks)]
    pub fn remove_links(&mut self, now: f64) -> Result<(), JsError> {
        js(self.session.remove_links(now))
    }

    /// `kind`: "paragraph", "quote" or "heading" (with `level` 1–6).
    #[wasm_bindgen(js_name = setBlockKind)]
    pub fn set_block_kind(&mut self, kind: &str, level: u8, now: f64) -> Result<(), JsError> {
        js(self.session.set_block_kind(kind, level, now))
    }

    /// `align`: "left", "center", "right" or "justify".
    #[wasm_bindgen(js_name = setAlign)]
    pub fn set_align(&mut self, align: &str, now: f64) -> Result<(), JsError> {
        js(self.session.set_align(align, now))
    }

    /// Sets a setting of the selected paragraphs by its name (ADR-0016), from its text, or
    /// takes it out.
    #[wasm_bindgen(js_name = setParagraphs)]
    pub fn set_paragraphs(
        &mut self,
        name: &str,
        value: Option<String>,
        now: f64,
    ) -> Result<(), JsError> {
        js(self.session.set_paragraphs(name, value.as_deref(), now))
    }

    /// Takes every setting but the alignment out of the selected paragraphs.
    #[wasm_bindgen(js_name = resetParagraphs)]
    pub fn reset_paragraphs(&mut self, now: f64) -> Result<(), JsError> {
        js(self.session.reset_paragraphs(now))
    }

    pub fn undo(&mut self) -> Result<bool, JsError> {
        self.session.undo().map_err(|e| JsError::new(&e))
    }

    pub fn redo(&mut self) -> Result<bool, JsError> {
        self.session.redo().map_err(|e| JsError::new(&e))
    }

    #[wasm_bindgen(js_name = canUndo)]
    pub fn can_undo(&self) -> bool {
        self.session.can_undo()
    }

    #[wasm_bindgen(js_name = canRedo)]
    pub fn can_redo(&self) -> bool {
        self.session.can_redo()
    }

    /// The marks typed text would get, as JSON.
    #[wasm_bindgen(js_name = typingMarks)]
    pub fn typing_marks(&self) -> String {
        self.session.typing_marks_json()
    }

    /// The marks, block kinds and alignments at the selection, and whether undo and
    /// redo are available, as JSON (see `json::selection_state`).
    #[wasm_bindgen(js_name = selectionState)]
    pub fn selection_state(&self) -> String {
        self.session.selection_state_json()
    }

    /// The selected text for the clipboard: one line per block.
    #[wasm_bindgen(js_name = selectedText)]
    pub fn selected_text(&self) -> String {
        self.session.selected_text()
    }

    /// The selection as blocks with their formatting, as a JSON array.
    #[wasm_bindgen(js_name = selectedBlocks)]
    pub fn selected_blocks(&self) -> String {
        self.session.selected_blocks_json()
    }

    /// The text of every block, separated by blank lines (debug only).
    #[wasm_bindgen(js_name = plainText)]
    pub fn plain_text(&self) -> String {
        self.session.plain_text()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn reports_core_version() {
        assert_eq!(super::engine_version(), lexi_core::version());
    }
}
