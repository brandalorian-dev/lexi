//! The editor as the editor view sees it: UTF-16 offsets, block ids as numbers,
//! names instead of enums, and JSON out. Plain Rust, so it is tested natively;
//! `lib.rs` only wraps it for WebAssembly.

use std::fmt::Write;

use lexi_core::find::{Finder, Match, Query};
use lexi_core::keywords::Keywords;
use lexi_core::markdown::{self, HeaderProblem, Source};
use lexi_core::metadata::{Bond, Field, Link, Name, Times};
use lexi_core::style::Setting;
use lexi_core::words::WordCount;
use lexi_core::{
    Align, BlockContent, BlockId, BlockKind, Document, Editor, Format, LinkAt, MarkKind, Marks,
    Metadata, ParagraphSetting, Position, Relink, Rework, Selection, Style,
};

use crate::convert::{from_utf16, to_utf16};
use crate::json;

pub type Result<T> = std::result::Result<T, String>;

pub struct Session {
    editor: Editor,
    /// What reading the Markdown kept, so unedited blocks are written back as read.
    source: Source,
    /// The style of the project, for what the file does not set.
    defaults: Style,
    /// As of the last [`Session::take_changes_json`].
    words: WordCount,
}

impl Session {
    fn new(document: Document, source: Source) -> Self {
        Self {
            words: WordCount::new(&document),
            editor: Editor::new(document),
            source,
            defaults: Style::default(),
        }
    }

    /// A document from Markdown (ADR-0010). Any text can be read.
    pub fn from_markdown(text: &str) -> Self {
        let file = markdown::read(text);
        Self::new(file.document, file.source)
    }

    /// The document as Markdown: unedited blocks exactly as read, the others in
    /// Lexi's form.
    pub fn markdown(&self) -> String {
        markdown::write(&self.editor.document_to_save(), &self.source)
    }

    /// A document from plain text: each non-blank line becomes a paragraph. Lines
    /// may end in "\n", "\r\n" or a lone "\r".
    pub fn from_text(text: &str) -> Result<Self> {
        let paragraphs: Vec<BlockContent> = text
            .split(['\n', '\r'])
            .map(str::trim_end)
            .filter(|line| !line.trim().is_empty())
            .map(BlockContent::paragraph)
            .collect::<std::result::Result<_, _>>()
            .map_err(|e| e.to_string())?;
        let doc = if paragraphs.is_empty() {
            Document::new()
        } else {
            Document::from_contents(paragraphs).map_err(|e| e.to_string())?
        };
        Ok(Self::new(doc, Source::default()))
    }

    /// The file's title was changed on disk, from the text `before` to `after`.
    pub fn follow_title(&mut self, before: &str, after: &str) {
        self.source.follow_title(before, after);
    }

    /// Links have got other targets on disk: the files `old`, by the names in the links, are
    /// called `new` in them now. The undo history follows too.
    pub fn follow_links(&mut self, old: Vec<String>, new: Vec<String>) {
        let to: Relink = old.into_iter().zip(new).collect();
        self.editor.keep_rework();
        self.editor.follow_links(&to);
        self.source.follow_links(&to);
    }

    /// The links to entries have got other words on disk or have gone, or the header says
    /// something else about the names of the entry; `after` is the text now if so. Then the
    /// links have followed as in [`follow_links`](Self::follow_links). The undo history follows
    /// too. With `back` that takes the last such change back.
    pub fn follow_rework(
        &mut self,
        mut rework: Rework,
        header: Option<(&str, &str)>,
        links: (Vec<String>, Vec<String>),
        back: bool,
    ) -> Result<()> {
        let to: Relink = links.0.into_iter().zip(links.1).collect();
        if let Some((before, after)) = header {
            let of = |text: &str| markdown::metadata_of(text).metadata;
            rework.set_header(of(before), of(after));
        }
        let done = if back {
            self.editor.rework_back(&rework, &to)
        } else {
            let done = self.editor.rework(&rework);
            self.editor.follow_links(&to);
            done
        };
        self.source.follow_links(&to);
        done.map_err(|e| e.to_string())
    }

    /// The file on disk says `after`, which Lexi has written. If the document says the same, it
    /// is written like that from now on. Returns whether it does.
    pub fn adopt(&mut self, after: &str) -> bool {
        let file = markdown::read(after);
        let mine = markdown::read(&self.markdown());
        if !mine.document.same_content(&file.document) {
            return false;
        }
        let saved = self.editor.document_to_save();
        let ids: Vec<_> = saved.blocks().iter().map(|b| b.id()).collect();
        if ids.len() == file.document.len() {
            self.source = file.source.with_ids(&file.document, &ids);
        }
        true
    }

    /// Whether a file that had the text `before` has `after` because its title and these links
    /// have changed (see [`Session::follow_links`]), and for no other reason. How it is
    /// written does not matter.
    pub fn explains(before: &str, after: &str, old: Vec<String>, new: Vec<String>) -> bool {
        let to: Relink = old.into_iter().zip(new).collect();
        markdown::same_but_title(&markdown::with_links(before, &to).0, after)
    }

    /// The same for a moment that has got another name.
    pub fn explains_moment(before: &str, after: &str, from: &str, to: &str) -> bool {
        let text = markdown::with_moment(before, from, to);
        text.is_some_and(|text| markdown::same_but_title(&text, after))
    }

    /// The same for a file whose links have changed each in its own way, as when undoing takes
    /// back what made two of them alike. If its text `after` differs from `before` only in the
    /// title and where the links lead, the document takes them over, and this returns true.
    pub fn take_links(&mut self, before: &str, after: &str) -> bool {
        if !markdown::differs_in_links(before, after) {
            return false;
        }
        let file = markdown::read(after);
        if !self.editor.take_links(&file.document) {
            return false;
        }
        let blocks = self.editor.document().blocks().iter();
        let ids: Vec<_> = blocks.map(|b| b.id()).collect();
        self.source = file.source.with_ids(&file.document, &ids);
        true
    }

    /// The files that links name, now or in the undo history.
    pub fn link_names(&self) -> Vec<String> {
        self.editor.link_names().into_iter().collect()
    }

    /// All blocks in order, as a JSON array.
    pub fn blocks_json(&self) -> String {
        let mut out = String::from("[");
        for (i, block) in self.editor.document().blocks().iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            json::block(&mut out, block);
        }
        out.push(']');
        out
    }

    /// What changed since the last call, as JSON:
    /// `{"updated":[blocks],"removed":[ids],"order":[ids] or null,"style":bool,
    /// "metadata":bool}`. `order` lists
    /// every block id in order, and is only sent when blocks were added, removed or
    /// moved.
    pub fn take_changes_json(&mut self) -> String {
        let changes = self.editor.take_changes();
        let doc = self.editor.document();
        self.words.follow(doc, &changes);
        let mut out = String::from("{\"updated\":[");
        for (i, id) in changes.updated.iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            if let Some(block) = doc.block(*id) {
                json::block(&mut out, block);
            }
        }
        out.push_str("],\"removed\":[");
        push_ids(&mut out, changes.removed.iter().copied());
        out.push_str("],\"order\":");
        if changes.structure {
            out.push('[');
            push_ids(&mut out, doc.blocks().iter().map(|b| b.id()));
            out.push(']');
        } else {
            out.push_str("null");
        }
        let (style, metadata) = (changes.style, changes.metadata);
        let _ = write!(out, ",\"style\":{style},\"metadata\":{metadata}}}");
        out
    }

    /// The style of the file, as JSON (see [`json::style`]).
    pub fn style_json(&self) -> String {
        let mut out = String::new();
        let header = self.source.header_style();
        json::style(
            &mut out,
            self.editor.document().style(),
            &self.defaults,
            header,
        );
        out
    }

    /// Sets what a setting is where the file does not set it: the project's value, or
    /// Lexi's own without one. This is no change of the document. Returns whether Lexi can
    /// use the value.
    pub fn set_default(&mut self, name: &str, value: Option<&str>) -> bool {
        let Some(setting) = Setting::from_key(name) else {
            return false;
        };
        self.defaults.drop_setting(setting);
        value.is_none_or(|value| self.defaults.set(setting, value))
    }

    /// The number of words, and of those selected: `[all]` or `[all, selected]`. As of the
    /// last [`Session::take_changes_json`].
    pub fn words(&self) -> Vec<f64> {
        let (doc, selection) = (self.editor.document(), self.editor.selection());
        std::iter::once(self.words.total())
            .chain(self.words.selected(doc, selection))
            .map(|n| n as f64)
            .collect()
    }

    /// Sets a setting of the style by its name in the header, from its text, such as
    /// "14pt". `None`, or the value it has without the file, takes it out of the header. An
    /// error leaves the style as it was.
    pub fn set_style(&mut self, name: &str, value: Option<&str>, now: f64) -> Result<()> {
        let setting = Setting::from_key(name).ok_or_else(|| format!("unknown setting {name:?}"))?;
        let mut style = self.editor.document().style().clone();
        if let Some(value) = value
            && !style.set(setting, value)
        {
            return Err(format!("Lexi cannot use {value:?} here."));
        }
        if value.is_none() || style.is_same(&self.defaults, setting) {
            style = self.without(&[setting]);
        }
        self.apply_style(style, now)
    }

    /// Takes every setting out of the file, as one undo step.
    pub fn reset_style(&mut self, now: f64) -> Result<()> {
        self.apply_style(self.without(&Setting::ALL), now)
    }

    /// The style without these settings. One that is not in the file needs no change.
    fn without(&self, settings: &[Setting]) -> Style {
        let mut style = self.editor.document().style().clone();
        let unusable = &self.source.header_style().unusable;
        for setting in settings {
            if style.text(*setting).is_some() || unusable.contains(setting) {
                style.drop_setting(*setting);
            }
        }
        style
    }

    fn apply_style(&mut self, style: Style, now: f64) -> Result<()> {
        self.source.check_style(&style).map_err(|e| match e {
            HeaderProblem::Invalid | HeaderProblem::NotEntries => {
                "The style cannot be changed, because the file's header cannot be read.".to_owned()
            }
            HeaderProblem::NotWritable => {
                "The style cannot be changed without damaging the file's header.".to_owned()
            }
        })?;
        self.editor.set_style(style, now).map_err(|e| e.to_string())
    }

    /// What the file says about itself, as JSON (see [`json::metadata`]).
    pub fn metadata_json(&self) -> String {
        let mut out = String::new();
        let header = self.source.header_metadata();
        json::metadata(&mut out, self.editor.document().metadata(), header);
        out
    }

    /// The files that the links in the text name, each once, in their order.
    pub fn text_links(&self) -> Vec<String> {
        self.editor.text_links()
    }

    /// Sets the abstract, as one undo step; one without words goes.
    pub fn set_summary(&mut self, text: &str, now: f64) -> Result<()> {
        let text = text.trim_end();
        self.change_metadata(now, |m| {
            m.summary = (!text.is_empty()).then(|| text.to_owned());
        })
    }

    /// Sets the tags, or the keywords. Of those that are alike only the first stays.
    pub fn set_words(&mut self, entry: &str, words: Vec<String>, now: f64) -> Result<()> {
        let mut new: Vec<String> = Vec::new();
        for word in &words {
            let word = word.trim();
            if !word.is_empty() && !new.iter().any(|w| w.to_lowercase() == word.to_lowercase()) {
                new.push(word.to_owned());
            }
        }
        match entry {
            "tags" => self.change_metadata(now, |m| m.tags = new),
            "keywords" => self.change_metadata(now, |m| m.keywords = new),
            _ => Err(format!("unknown entry {entry:?}")),
        }
    }

    /// Sets the names of an entry, as one step. `from` has the number that each has in the
    /// header now, or -1 for a new one; so what Lexi does not show of it stays. `texts` has five
    /// for each: the name, which is empty for that of the file, its kind, the moments after and
    /// until which it holds, and whether it is underlined in texts: "yes", "no" or nothing.
    pub fn set_names(&mut self, from: &[i32], texts: &[String], now: f64) -> Result<()> {
        let (all, rest) = texts.as_chunks::<5>();
        if all.len() != from.len() || !rest.is_empty() {
            return Err("each name needs a number and five texts".to_owned());
        }
        let all = all.iter().zip(from);
        let all = all.map(|([name, kind, after, until, underline], from)| {
            let name = Name {
                name: Some(name.clone()),
                kind: Some(kind.clone()),
                underline: match &**underline {
                    "yes" => Some(true),
                    "no" => Some(false),
                    _ => None,
                },
                times: Times {
                    after: Some(after.clone()),
                    until: Some(until.clone()),
                },
                ..Name::default()
            };
            (usize::try_from(*from).ok(), name)
        });
        let mut metadata = self.editor.document().metadata().clone();
        if !metadata.set_names(all) {
            return Err("This name is no longer there.".to_owned());
        }
        self.change_metadata(now, |m| m.names = metadata.names)
    }

    /// Fills in a field of an entry; one without text goes.
    pub fn set_field(&mut self, name: &str, text: &str, now: f64) -> Result<()> {
        let (name, text) = (name.trim(), text.trim_end());
        let fields = &self.editor.document().metadata().fields;
        if (fields.iter()).any(|f| f.name == name && f.value.is_none()) {
            return Err(format!("Lexi cannot change \u{201c}{name}\u{201d}."));
        }
        if name.is_empty() {
            return Err("A field needs a name.".to_owned());
        }
        self.change_metadata(now, |m| {
            if text.is_empty() {
                m.fields.retain(|f| f.name != name);
            } else if let Some(field) = m.fields.iter_mut().find(|f| f.name == name) {
                field.value = Some(text.to_owned());
            } else {
                m.fields.push(Field::new(name, text));
            }
        })
    }

    /// Fills in a field of a group, such as one of the outfits; one without text goes, and with
    /// its last one the group. A number behind the last group makes a new one.
    pub fn set_in_group(
        &mut self,
        field: &str,
        at: usize,
        name: &str,
        text: &str,
        now: f64,
    ) -> Result<()> {
        let text = text.trim_end();
        self.change_groups(field, now, |m| m.set_in_group(field, at, name, text))
    }

    /// Sets what a field was until a moment (ADR-0019); an empty text for nothing yet, and
    /// `None` to take it out of the history.
    pub fn set_past(
        &mut self,
        until: &str,
        field: &str,
        text: Option<&str>,
        now: f64,
    ) -> Result<()> {
        let text = text.map(str::trim_end);
        self.change_groups(field, now, |m| m.set_past(until, field, text))
    }

    pub fn set_past_note(&mut self, until: &str, note: &str, now: f64) -> Result<()> {
        self.change_metadata(now, |m| m.set_past_note(until, note))
    }

    pub fn drop_past(&mut self, until: &str, now: f64) -> Result<()> {
        self.change_metadata(now, |m| m.drop_past(until))
    }

    /// Lets the file take place at a moment, or at none in particular (ADR-0019). `moments` are
    /// those of the project.
    pub fn set_moment(&mut self, moment: Option<&str>, moments: &[String], now: f64) -> Result<()> {
        self.change_metadata(now, |m| m.set_moment(moment, moments))
    }

    /// Gives a moment another name, as was done in the file on disk; no edit.
    pub fn follow_moment(&mut self, from: &str, to: &str) {
        self.editor.follow_moment(from, to);
    }

    /// Puts a new group with this field in front of the group `at`, or behind the last one.
    pub fn insert_group(
        &mut self,
        field: &str,
        at: usize,
        name: &str,
        text: &str,
        now: f64,
    ) -> Result<()> {
        let text = text.trim_end();
        self.change_groups(field, now, |m| m.insert_group(field, at, name, text))
    }

    fn change_groups(
        &mut self,
        field: &str,
        now: f64,
        change: impl Fn(&mut Metadata) -> bool,
    ) -> Result<()> {
        let mut is_possible = true;
        self.change_metadata(now, |m| {
            let mut changed = m.clone();
            is_possible = change(&mut changed);
            if is_possible {
                *m = changed;
            }
        })?;
        if is_possible {
            Ok(())
        } else {
            Err(format!("Lexi cannot change \u{201c}{field}\u{201d}."))
        }
    }

    pub fn drop_group(&mut self, field: &str, at: usize, now: f64) -> Result<()> {
        self.change_metadata(now, |m| m.drop_group(field, at))
    }

    /// Whether the page lacks one of these headings.
    pub fn lacks_headings(&self, levels: &[u8], texts: &[String]) -> bool {
        !(self.editor)
            .missing_headings(&headings(levels, texts))
            .is_empty()
    }

    /// Adds those that it lacks at its end, as one step.
    pub fn add_headings(&mut self, levels: &[u8], texts: &[String], now: f64) -> Result<()> {
        let added = self
            .editor
            .add_missing_headings(&headings(levels, texts), now);
        added.map_err(|e| e.to_string())
    }

    /// Gives a field another name.
    pub fn rename_field(&mut self, name: &str, to: &str, now: f64) -> Result<()> {
        let to = to.trim();
        let fields = &self.editor.document().metadata().fields;
        if to.is_empty() || to == name {
            return Ok(());
        }
        if fields.iter().any(|f| f.name == to) {
            return Err(format!("There is a field \u{201c}{to}\u{201d} already."));
        }
        self.change_metadata(now, |m| {
            // What it was before goes along.
            let past = m.history.iter_mut().map(|p| &mut p.fields);
            for fields in past.chain([&mut m.fields]) {
                if fields.iter().all(|f| f.name != to) {
                    let same = fields.iter_mut().filter(|f| f.name == name);
                    same.for_each(|f| to.clone_into(&mut f.name));
                }
            }
        })
    }

    /// Adds a link to the header, with a kind for a relationship. `target` is as in `[[…]]`.
    pub fn add_link(&mut self, target: &str, kind: Option<&str>, now: f64) -> Result<()> {
        self.change_metadata(now, |m| m.links.push(Link::new(target, kind)))
    }

    /// Lets the links of one bond that say one of `targets` have the bond `into`, in one step;
    /// without it they go.
    /// By what they say and not by number: the header may have changed since it was read.
    pub fn change_links(
        &mut self,
        targets: &[String],
        bond: &Bond,
        into: Option<&Bond>,
        now: f64,
    ) -> Result<()> {
        self.change_metadata(now, |m| {
            m.change_links(bond, into, |target| targets.iter().any(|t| t == target));
        })
    }

    /// Sets the note of the links of one bond that say one of `targets`, in one step.
    pub fn set_note(
        &mut self,
        targets: &[String],
        bond: &Bond,
        note: &str,
        now: f64,
    ) -> Result<()> {
        self.change_metadata(now, |m| {
            m.set_note(bond, note, |target| targets.iter().any(|t| t == target));
        })
    }

    fn change_metadata(&mut self, now: f64, change: impl FnOnce(&mut Metadata)) -> Result<()> {
        let mut metadata = self.editor.document().metadata().clone();
        change(&mut metadata);
        self.source.check_metadata(&metadata).map_err(|e| match e {
            HeaderProblem::Invalid | HeaderProblem::NotEntries => {
                "This cannot be changed, because the file's header cannot be read.".to_owned()
            }
            HeaderProblem::NotWritable => {
                "This cannot be changed without damaging the file's header.".to_owned()
            }
        })?;
        let set = self.editor.set_metadata(metadata, now);
        set.map_err(|e| e.to_string())
    }

    /// The selection as `[anchorBlock, anchorOffset, headBlock, headOffset]`.
    pub fn selection(&self) -> [f64; 4] {
        let sel = self.editor.selection();
        let (ab, ao) = self.position_to_js(sel.anchor);
        let (hb, ho) = self.position_to_js(sel.head);
        [ab, ao, hb, ho]
    }

    pub fn set_selection(&mut self, ab: f64, ao: f64, hb: f64, ho: f64) -> Result<()> {
        let sel = Selection::new(
            self.position_from_js(ab, ao)?,
            self.position_from_js(hb, ho)?,
        );
        self.editor.set_selection(sel).map_err(|e| e.to_string())
    }

    pub fn insert_text(&mut self, text: &str, now: f64) -> Result<()> {
        self.editor
            .insert_text(text, now)
            .map_err(|e| e.to_string())
    }

    pub fn type_text(&mut self, text: &str, now: f64) -> Result<()> {
        self.editor.type_text(text, now).map_err(|e| e.to_string())
    }

    /// The matches in the document or in one block, as `[block, start, end, …]`.
    pub fn find(
        &self,
        text: &str,
        match_case: bool,
        whole_words: bool,
        block: Option<f64>,
    ) -> Vec<f64> {
        let doc = self.editor.document();
        let finder = finder(text, match_case, whole_words);
        let blocks = match block {
            Some(id) => id_from_js(id)
                .ok()
                .and_then(|id| doc.block(id))
                .map_or(&[][..], std::slice::from_ref),
            None => doc.blocks(),
        };
        let mut out = Vec::new();
        for block in blocks {
            // Counted on from one match to the next, as a long paragraph can have many.
            let (mut at, mut at16) = (0, 0);
            let mut utf16 = |offset: usize| {
                at16 += to_utf16(&block.text()[at..], offset - at);
                at = offset;
                at16 as f64
            };
            for m in finder.find_in(block) {
                out.extend([id_to_js(m.block), utf16(m.start), utf16(m.end)]);
            }
        }
        out
    }

    /// Nothing for a block that is not there.
    pub fn mentions_in(&self, block: f64, keywords: &Keywords, own: Option<u32>) -> Vec<f64> {
        let id = id_from_js(block).ok();
        let Some(block) = id.and_then(|id| self.editor.document().block(id)) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let (mut at, mut at16) = (0, 0);
        let mut utf16 = |offset: usize| {
            at16 += to_utf16(&block.text()[at..], offset - at);
            at = offset;
            at16 as f64
        };
        for m in keywords.find_in(block, own) {
            out.extend([utf16(m.start), utf16(m.end), m.entries.len() as f64]);
            out.extend(m.entries.iter().map(|e| f64::from(*e)));
        }
        out
    }

    pub fn replace_match(
        &mut self,
        block: f64,
        start: f64,
        end: f64,
        with: &str,
        aids: bool,
        now: f64,
    ) -> Result<()> {
        let start = self.position_from_js(block, start)?;
        let end = self.position_from_js(block, end)?;
        let place = Match {
            block: start.block,
            start: start.offset,
            end: end.offset,
        };
        self.editor
            .replace_matches(&[place], with, aids, now)
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    pub fn replace_all(
        &mut self,
        text: &str,
        match_case: bool,
        whole_words: bool,
        with: &str,
        aids: bool,
        now: f64,
    ) -> Result<usize> {
        let matches = finder(text, match_case, whole_words).find(self.editor.document());
        self.editor
            .replace_matches(&matches, with, aids, now)
            .map_err(|e| e.to_string())
    }

    pub fn paste_text(&mut self, text: &str, now: f64) -> Result<()> {
        self.editor.paste_text(text, now).map_err(|e| e.to_string())
    }

    pub fn paste_blocks(&mut self, blocks: &[BlockContent], now: f64) -> Result<()> {
        self.editor
            .paste_blocks(blocks.to_vec(), now)
            .map_err(|e| e.to_string())
    }

    pub fn split_block(&mut self, now: f64) -> Result<()> {
        self.editor.split_block(now).map_err(|e| e.to_string())
    }

    pub fn insert_line_break(&mut self, now: f64) -> Result<()> {
        self.editor
            .insert_line_break(now)
            .map_err(|e| e.to_string())
    }

    pub fn insert_paragraph_before(&mut self, now: f64) -> Result<()> {
        self.editor
            .insert_paragraph_before(now)
            .map_err(|e| e.to_string())
    }

    pub fn insert_scene_break(&mut self, now: f64) -> Result<()> {
        self.editor
            .insert_scene_break(now)
            .map_err(|e| e.to_string())
    }

    pub fn delete_backward(&mut self, now: f64) -> Result<()> {
        self.editor.delete_backward(now).map_err(|e| e.to_string())
    }

    pub fn delete_forward(&mut self, now: f64) -> Result<()> {
        self.editor.delete_forward(now).map_err(|e| e.to_string())
    }

    pub fn delete_selection(&mut self, now: f64) -> Result<()> {
        self.editor.delete_selection(now).map_err(|e| e.to_string())
    }

    /// `mark`: "bold", "italic", "underline" or "strikethrough".
    pub fn toggle_mark(&mut self, mark: &str, now: f64) -> Result<()> {
        let mark = match mark {
            "bold" => MarkKind::Bold,
            "italic" => MarkKind::Italic,
            "underline" => MarkKind::Underline,
            "strikethrough" => MarkKind::Strikethrough,
            other => return Err(format!("unknown mark {other:?}")),
        };
        self.editor
            .toggle_mark(mark, now)
            .map_err(|e| e.to_string())
    }

    /// The link at a place, as JSON (see `json::link`).
    pub fn link_at_json(&self, block: f64, offset16: f64) -> Result<String> {
        let link = self.editor.link_at(self.position_from_js(block, offset16)?);
        Ok(self.link_json(link.as_ref()))
    }

    /// The first of the links that the selection touches, or the one at the caret, as JSON.
    pub fn selected_link_json(&self) -> String {
        self.link_json(self.editor.links_at_selection().first())
    }

    fn link_json(&self, link: Option<&LinkAt>) -> String {
        let mut out = String::new();
        let block = link.and_then(|l| self.editor.document().block(l.block));
        json::link(&mut out, link, block.map_or("", |b| b.text()));
        out
    }

    /// Puts a link that shows `words` in the place of the text between two offsets of a block.
    pub fn insert_link(
        &mut self,
        block: f64,
        (start, end): (f64, f64),
        to: &Marks,
        words: &str,
        now: f64,
    ) -> Result<()> {
        let from = self.position_from_js(block, start)?;
        let over = Selection::new(from, self.position_from_js(block, end)?);
        self.editor
            .insert_link(over, to, words, now)
            .map_err(|e| e.to_string())
    }

    /// Lets the selected text be a link.
    pub fn link_selection(&mut self, to: &Marks, now: f64) -> Result<()> {
        self.editor
            .link_selection(to, now)
            .map_err(|e| e.to_string())
    }

    pub fn remove_links(&mut self, now: f64) -> Result<()> {
        self.editor.remove_links(now).map_err(|e| e.to_string())
    }

    /// `kind`: "paragraph", "quote" or "heading" (with `level` 1–6).
    pub fn set_block_kind(&mut self, kind: &str, level: u8, now: f64) -> Result<()> {
        let kind = match kind {
            "paragraph" => BlockKind::Paragraph,
            "quote" => BlockKind::BlockQuote,
            "heading" if (1..=6).contains(&level) => BlockKind::Heading(level),
            other => return Err(format!("unknown block kind {other:?} (level {level})")),
        };
        self.editor
            .set_block_kind(kind, now)
            .map_err(|e| e.to_string())
    }

    /// `align`: "left", "center", "right" or "justify".
    pub fn set_align(&mut self, align: &str, now: f64) -> Result<()> {
        let align =
            Align::from_name(align).ok_or_else(|| format!("unknown alignment {align:?}"))?;
        self.editor.set_align(align, now).map_err(|e| e.to_string())
    }

    /// Sets a setting of the selected paragraphs and quotes by its name (ADR-0016), from its
    /// text, such as "0.5in", or takes it out. An error leaves them as they were.
    pub fn set_paragraphs(&mut self, name: &str, value: Option<&str>, now: f64) -> Result<()> {
        let setting =
            ParagraphSetting::from_key(name).ok_or_else(|| format!("unknown setting {name:?}"))?;
        let file = self.editor.document().style().over(&self.defaults);
        if let Some(value) = value
            && !Format::default().set(setting, value)
        {
            return Err(format!("Lexi cannot use {value:?} here."));
        }
        self.editor
            .change_settings(
                |format| {
                    // The value is one that can be used.
                    if !value.is_some_and(|value| format.choose(setting, value, &file)) {
                        format.drop_setting(setting);
                    }
                },
                now,
            )
            .map_err(|e| e.to_string())
    }

    /// Takes every setting but the alignment out of the selected paragraphs, as one undo
    /// step.
    pub fn reset_paragraphs(&mut self, now: f64) -> Result<()> {
        self.editor
            .change_settings(|format| *format = Format::from(format.align), now)
            .map_err(|e| e.to_string())
    }

    pub fn undo(&mut self) -> Result<bool> {
        self.editor.undo().map_err(|e| e.to_string())
    }

    pub fn redo(&mut self) -> Result<bool> {
        self.editor.redo().map_err(|e| e.to_string())
    }

    pub fn can_undo(&self) -> bool {
        self.editor.can_undo()
    }

    pub fn can_redo(&self) -> bool {
        self.editor.can_redo()
    }

    /// The marks typed text would get, as JSON.
    pub fn typing_marks_json(&self) -> String {
        let mut out = String::new();
        json::marks(&mut out, &self.editor.typing_marks());
        out
    }

    /// What the toolbar shows, as JSON (see [`json::selection_state`]).
    pub fn selection_state_json(&self) -> String {
        let mut out = String::new();
        json::selection_state(
            &mut out,
            &self.editor.selection_state(),
            self.can_undo(),
            self.can_redo(),
        );
        out
    }

    /// The selected text for the clipboard (see `Editor::selected_text`).
    pub fn selected_text(&self) -> String {
        self.editor.selected_text()
    }

    /// The selection as blocks with their formatting, as a JSON array of blocks without
    /// ids (see `Editor::selected_blocks`).
    pub fn selected_blocks_json(&self) -> String {
        let mut out = String::from("[");
        for (i, block) in self.editor.selected_blocks().iter().enumerate() {
            if i > 0 {
                out.push(',');
            }
            json::content(&mut out, block);
        }
        out.push(']');
        out
    }

    /// The text of every block, separated by blank lines.
    pub fn plain_text(&self) -> String {
        let texts: Vec<&str> = self
            .editor
            .document()
            .blocks()
            .iter()
            .map(|b| b.text())
            .collect();
        texts.join("\n\n")
    }

    fn position_to_js(&self, pos: Position) -> (f64, f64) {
        let text = self
            .editor
            .document()
            .block(pos.block)
            .map_or("", |b| b.text());
        (id_to_js(pos.block), to_utf16(text, pos.offset) as f64)
    }

    fn position_from_js(&self, block: f64, offset16: f64) -> Result<Position> {
        let id = id_from_js(block)?;
        let block = self
            .editor
            .document()
            .block(id)
            .ok_or_else(|| format!("no block with id {block}"))?;
        let offset16 = whole(offset16).ok_or_else(|| format!("bad offset {offset16}"))?;
        Ok(Position::new(id, from_utf16(block.text(), offset16)?))
    }
}

/// Block ids stay at or below 2^53 − 1 ([`BlockId::MAX`]), so a JavaScript number
/// holds them exactly.
fn id_to_js(id: BlockId) -> f64 {
    id.0 as f64
}

fn finder(text: &str, match_case: bool, whole_words: bool) -> Finder {
    Finder::new(&Query {
        text: text.to_owned(),
        match_case,
        whole_words,
    })
}

fn id_from_js(id: f64) -> Result<BlockId> {
    whole(id)
        .map(|n| BlockId(n as u64))
        .filter(|id| *id <= BlockId::MAX)
        .ok_or_else(|| format!("bad block id {id}"))
}

/// `x` as a whole, non-negative number, if it is one.
fn whole(x: f64) -> Option<usize> {
    (x.is_finite() && x >= 0.0 && x.fract() == 0.0 && x <= BlockId::MAX.0 as f64)
        .then_some(x as usize)
}

fn push_ids(out: &mut String, ids: impl Iterator<Item = BlockId>) {
    for (i, id) in ids.enumerate() {
        if i > 0 {
            out.push(',');
        }
        out.push_str(&id.0.to_string());
    }
}

fn headings<'a>(levels: &[u8], texts: &'a [String]) -> Vec<(u8, &'a str)> {
    let texts = texts.iter().map(String::as_str);
    levels.iter().copied().zip(texts).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use lexi_core::Web;

    #[test]
    fn puts_links_in_the_text() {
        let mut s = Session::from_markdown("é see [[ma now");
        let to = |target: &str| Marks {
            link: Some(target.to_owned()),
            ..Marks::none()
        };
        s.insert_link(1.0, (6.0, 10.0), &to("Mara Hale"), "Mara", 0.0)
            .unwrap();
        assert_eq!(s.markdown(), "é see [[Mara Hale|Mara]] now");
        assert_eq!(s.selection(), [1.0, 10.0, 1.0, 10.0]);
        let link = concat!(
            r#"{"block":1,"start":6,"end":10,"bold":false,"italic":false,"underline":false,"#,
            r#""strikethrough":false,"link":"Mara Hale","web":null}"#
        );
        assert_eq!(s.link_at_json(1.0, 6.0).unwrap(), link);
        assert_eq!(s.selected_link_json(), link);
        assert_eq!(s.link_at_json(1.0, 5.0).unwrap(), "null");
        assert!(s.link_at_json(1.0, 99.0).is_err());
        s.remove_links(0.0).unwrap();
        assert_eq!(s.markdown(), "é see Mara now");
        s.set_selection(1.0, 0.0, 1.0, 1.0).unwrap();
        let web = Web {
            address: "https://a".into(),
            title: "\"b\"".into(),
        };
        let web = Marks {
            web: Some(web),
            ..Marks::none()
        };
        s.link_selection(&web, 0.0).unwrap();
        assert_eq!(s.markdown(), "[é](https://a \"\\\"b\\\"\") see Mara now");
        let json = s.selected_link_json();
        assert!(json.ends_with(r#""link":null,"web":{"address":"https://a","title":"\"b\""}}"#));
    }

    #[test]
    fn loads_text_as_paragraphs() {
        let s = Session::from_text("One.\r\n\r\nTwo.\n   \nThree.\rFour.").unwrap();
        assert_eq!(s.plain_text(), "One.\n\nTwo.\n\nThree.\n\nFour.");
        assert_eq!(Session::from_text("").unwrap().plain_text(), "");
    }

    #[test]
    fn markdown_round_trip_keeps_unedited_blocks() {
        let text = "# Title\n\nOne\nwrapped.\n\nTwo.\n";
        let mut s = Session::from_markdown(text);
        assert_eq!(s.markdown(), text);
        // Type at the end of "Two." (block 3, 4 UTF-16 units).
        s.set_selection(3.0, 4.0, 3.0, 4.0).unwrap();
        s.insert_text(" **Three**", 0.0).unwrap();
        assert_eq!(
            s.markdown(),
            "# Title\n\nOne\nwrapped.\n\nTwo. \\*\\*Three\\*\\*\n"
        );
    }

    #[test]
    fn follows_a_new_title_with_its_undo_history() {
        let mut s = Session::from_markdown("One\n");
        s.set_selection(1.0, 3.0, 1.0, 3.0).unwrap();
        s.insert_text("!", 0.0).unwrap();
        let titled = "---\ntitle: \"Who?\"\n---\n\nOne!\n";
        s.follow_title("One!\n", titled);
        assert_eq!(s.markdown(), titled);
        assert!(s.undo().unwrap());
        assert_eq!(s.markdown(), titled.replace('!', ""));
        s.follow_title(titled, "One!\n");
        assert_eq!(s.markdown(), "One\n");
    }

    #[test]
    fn follows_other_words_and_names() {
        use lexi_core::LinkWords;
        let before = "---\nnames:\n  - name: Mara\n---\n\n[[Mara]] ran.\n";
        let after = "---\nnames:\n  - name: Nora\n---\n\n[[Nora]] ran.\n";
        let say = |old: &str, new: &str, target: &str| {
            let words = [(old.to_owned(), new.to_owned())].into_iter().collect();
            let mut rework = Rework::default();
            rework.add([target.to_owned()], LinkWords::Say(words));
            rework
        };
        let links = |old: &str, new: &str| (vec![old.to_owned()], vec![new.to_owned()]);
        let mut s = Session::from_markdown(before);
        s.set_selection(1.0, 9.0, 1.0, 9.0).unwrap();
        s.insert_text("!", 0.0).unwrap();
        let rework = say("Mara", "Nora", "Mara");
        let header = Some((before, after));
        s.follow_rework(rework, header, links("Mara", "Nora"), false)
            .unwrap();
        assert_eq!(s.markdown(), after.replace("ran.", "ran.!"));
        // What was typed can still be undone, and nothing brings the old name back.
        assert!(s.undo().unwrap());
        assert_eq!(s.markdown(), after);
        assert!(!s.undo().unwrap());
        // As Lexi has written it.
        let other = after.replace("[[Nora]]", "[[Nora|Nora]]");
        assert!(s.adopt(&other));
        assert_eq!(s.markdown(), other);
        assert!(!s.adopt(&other.replace("ran", "walked")));
        assert_eq!(s.markdown(), other);
        let back = say("Nora", "Mara", "Nora");
        s.follow_rework(back, Some((after, before)), links("Nora", "Mara"), true)
            .unwrap();
        assert_eq!(s.plain_text(), "Mara ran.");
        assert!(s.markdown().contains("name: Mara"));
    }

    #[test]
    fn follows_links() {
        let mut s = Session::from_markdown("[[Mara]] ran.\n");
        s.set_selection(1.0, 0.0, 1.0, 4.0).unwrap();
        s.insert_text("She", 0.0).unwrap();
        s.take_changes_json();
        assert_eq!(s.link_names(), ["Mara"]);
        s.follow_links(vec!["Mara".into()], vec!["Nora".into()]);
        assert!(s.undo().unwrap());
        assert_eq!(s.markdown(), "[[Nora|Mara]] ran.\n");
        assert!(s.take_changes_json().contains("Nora"));
        let explains = |after: &str| {
            let (old, new) = (vec!["Mara".into()], vec!["Nora".into()]);
            Session::explains("[[Mara]] ran.\n", after, old, new)
        };
        assert!(explains("---\ntitle: x\n---\n\n[[Nora|Mara]] ran."));
        assert!(!explains("[[Nora|Mara]] walked.\n"));
        assert!(!explains("[[Mara]] ran.\n"));

        // An entry that Lexi does not know, and a comment, are something else.
        let header = |more: &str| format!("---\naliases: [x]{more}\n---\n\n[[Mara]]\n");
        let explains = |after: &str| Session::explains(&header(""), after, Vec::new(), Vec::new());
        assert!(explains(&header("")));
        assert!(!explains(&header("\nb: 1")));
        assert!(!explains(&header(" # mine")));
    }

    #[test]
    fn links_that_became_alike_get_their_own_targets_back() {
        let before = "---\nx: 1\n---\n\n[[Nora|Mara]]  and *[[Nora]]*\n\n- [[Nora|a]]\n";
        let after = "---\nx: 1\n---\n\n[[Mara]]  and *[[Nora]]*\n\n- [[Other|a]]\n";
        let mut s = Session::from_markdown(before);
        s.insert_text("x", 0.0).unwrap();
        assert!(!s.take_links(before, &after.replace("x: 1", "x: 2")));
        assert!(s.take_links(before, after));
        // What nobody has written in keeps its form.
        let list = "\n\n- [[Other|a]]\n";
        assert!(s.markdown().contains("x[[Mara]]  and [[Nora|*Nora*]]"));
        assert!(s.markdown().ends_with(list));
        assert!(s.undo().unwrap());
        assert_eq!(s.markdown(), after);
    }

    #[test]
    fn finds_and_replaces_with_utf16_offsets() {
        let mut s = Session::from_markdown("é🙂 One 🙂 one\n\n- one\n\none\n");
        let all = [1.0, 4.0, 7.0, 1.0, 11.0, 14.0, 3.0, 0.0, 3.0];
        assert_eq!(s.find("one", false, false, None), all);
        assert_eq!(s.find("one", false, false, Some(1.0)), all[..6]);
        assert_eq!(s.find("one", true, true, Some(1.0)), all[3..6]);
        assert!(s.find("one", false, false, Some(99.0)).is_empty());
        s.replace_match(1.0, 4.0, 7.0, "Two", true, 0.0).unwrap();
        assert_eq!(s.selection(), [1.0, 7.0, 1.0, 7.0]);
        assert_eq!(s.replace_all("one", false, false, "x", true, 0.0), Ok(2));
        assert_eq!(s.markdown(), "é🙂 Two 🙂 x\n\n- one\n\nx\n");
        assert!(s.replace_match(2.0, 0.0, 1.0, "x", true, 0.0).is_err());
    }

    #[test]
    fn selection_uses_utf16_offsets() {
        let mut s = Session::from_text("a🙂b").unwrap();
        s.set_selection(1.0, 3.0, 1.0, 1.0).unwrap();
        assert_eq!(s.selection(), [1.0, 3.0, 1.0, 1.0]);
        // Inside the emoji's surrogate pair.
        assert!(s.set_selection(1.0, 2.0, 1.0, 2.0).is_err());
        assert!(s.set_selection(1.5, 0.0, 1.0, 0.0).is_err());
        assert!(s.set_selection(9.0, 0.0, 9.0, 0.0).is_err());
    }

    #[test]
    fn editing_reports_changes() {
        let mut s = Session::from_text("ab").unwrap();
        s.take_changes_json();
        s.set_selection(1.0, 2.0, 1.0, 2.0).unwrap();
        s.insert_text("🙂", 0.0).unwrap();
        assert_eq!(s.selection(), [1.0, 4.0, 1.0, 4.0]);
        assert_eq!(
            s.take_changes_json(),
            concat!(
                r#"{"updated":[{"id":1,"kind":"paragraph","level":0,"align":"left","#,
                r#""text":"ab🙂","runs":[]}],"removed":[],"order":null,"style":false,"metadata":false}"#
            )
        );
        s.split_block(100.0).unwrap();
        let changes = s.take_changes_json();
        assert!(
            changes.ends_with(r#""removed":[],"order":[1,2],"style":false,"metadata":false}"#),
            "{changes}"
        );
        assert!(s.undo().unwrap());
        assert!(
            s.take_changes_json()
                .ends_with(r#""removed":[2],"order":[1],"style":false,"metadata":false}"#)
        );
    }

    #[test]
    fn copies_the_selection_as_blocks() {
        let mut s = Session::from_markdown("# é**Ti**tle\n\n- a\n");
        s.set_selection(1.0, 1.0, 2.0, 0.0).unwrap();
        assert_eq!(
            s.selected_blocks_json(),
            concat!(
                r#"[{"kind":"heading","level":1,"align":"left","text":"Title","runs":["#,
                r#"{"start":0,"end":2,"bold":true,"italic":false,"underline":false,"#,
                r#""strikethrough":false,"link":null,"web":null}]},"#,
                r#"{"kind":"raw","level":0,"align":"left","text":"- a","runs":[],"raw":"list"}]"#
            )
        );
        let blocks = [BlockContent::scene_break()];
        s.paste_blocks(&blocks, 0.0).unwrap();
        assert_eq!(s.markdown(), "# é\n\n***\n");
    }

    #[test]
    fn reports_the_state_of_the_selection() {
        let mut s = Session::from_markdown("# **Ti**tle\n\n<!-- center -->\nText\n");
        s.set_selection(1.0, 0.0, 2.0, 4.0).unwrap();
        s.toggle_mark("italic", 0.0).unwrap();
        assert_eq!(
            s.selection_state_json(),
            concat!(
                r#"{"bold":"some","italic":"all","underline":"none","strikethrough":"none","#,
                r#""kinds":[{"kind":"heading","level":1},{"kind":"paragraph","level":0}],"#,
                r#""aligns":["left","center"],"paragraphs":[{"settings":{},"startsFlush":true}],"#,
                r#""canUndo":true,"canRedo":false}"#
            )
        );
    }

    #[test]
    fn changes_the_settings_of_the_selected_paragraphs() {
        let mut s = Session::from_markdown("# T\n\nOne\n\n<!-- center -->\nTwo\n\nThree\n");
        s.set_selection(1.0, 0.0, 3.0, 1.0).unwrap();
        s.set_paragraphs("left-indent", Some("0.5in"), 0.0).unwrap();
        s.set_paragraphs("line-spacing", Some("1"), 0.0).unwrap();
        assert_eq!(
            s.markdown(),
            concat!(
                "# T\n\n<!-- left-indent: 0.5in; line-spacing: 1 -->\nOne\n\n",
                "<!-- center; left-indent: 0.5in; line-spacing: 1 -->\nTwo\n\nThree\n"
            )
        );
        assert!(s.set_paragraphs("line-spacing", Some("9"), 0.0).is_err());
        assert!(s.set_paragraphs("size", Some("5"), 0.0).is_err());
        assert!(s.set_paragraphs("font", Some("A; B"), 0.0).is_err());
        assert!(s.set_paragraphs("weight", Some("700"), 0.0).is_err());
        s.set_paragraphs("font", Some("Arial"), 0.0).unwrap();
        s.set_paragraphs("size", Some("11pt"), 0.0).unwrap();
        assert!(s.markdown().contains(
            "<!-- center; font: Arial; size: 11pt; left-indent: 0.5in; line-spacing: 1 -->\nTwo"
        ));
        s.set_paragraphs("font", Some("Georgia"), 0.0).unwrap();
        s.set_paragraphs("size", Some("12"), 0.0).unwrap();
        // What the file has anyway is not kept, and neither is a zero that changes nothing.
        assert!(s.set_default("line-spacing", Some("2")));
        s.set_paragraphs("line-spacing", Some("2"), 0.0).unwrap();
        s.set_paragraphs("left-indent", Some("0cm"), 0.0).unwrap();
        s.set_paragraphs("indent", Some("0in"), 0.0).unwrap();
        let state = s.selection_state_json();
        let expected = r#""paragraphs":[{"settings":{"indent":"0in"},"startsFlush":true}]"#;
        assert!(state.contains(expected), "{state}");
        s.set_paragraphs("indent", None, 0.0).unwrap();
        assert_eq!(
            s.markdown(),
            "# T\n\nOne\n\n<!-- center -->\nTwo\n\nThree\n"
        );
        s.undo().unwrap();
        s.reset_paragraphs(0.0).unwrap();
        assert_eq!(
            s.markdown(),
            "# T\n\nOne\n\n<!-- center -->\nTwo\n\nThree\n"
        );
        s.undo().unwrap();
        assert!(s.markdown().contains("<!-- center; indent: 0in -->"));
    }

    #[test]
    fn changes_the_style() {
        let text = "---\ntitle: x\nstyle:\n  size: big\n---\n\nOne\n";
        let mut s = Session::from_markdown(text);
        assert_eq!(
            s.style_json(),
            concat!(
                r#"{"font":"Georgia","size":12,"indent":{"value":0.2,"unit":"in","points":14.4},"#,
                r#""lineSpacing":1.25,"paragraphSpacing":0,"isDefault":false,"unusable":["size"],"problem":null}"#
            )
        );
        s.set_style("indent", Some("1cm"), 0.0).unwrap();
        assert!(s.take_changes_json().contains(r#""style":true"#));
        assert!(
            s.style_json()
                .contains(r#""value":1,"unit":"cm","points":28.346"#)
        );
        assert!(s.set_style("size", Some("1000"), 0.0).is_err());
        assert!(s.set_style("shape", None, 0.0).is_err());
        s.set_style("size", Some("14"), 0.0).unwrap();
        assert!(s.style_json().contains(r#""size":14"#));
        assert!(s.style_json().contains(r#""unusable":[]"#));
        s.reset_style(0.0).unwrap();
        assert_eq!(s.markdown(), "---\ntitle: x\n---\n\nOne\n");
        assert!(s.style_json().contains(r#""isDefault":true"#));
        assert!(s.undo().unwrap() && s.undo().unwrap() && s.undo().unwrap());
        assert_eq!(s.markdown(), text);

        let mut locked = Session::from_markdown("---\na: b: c\n---\n");
        assert!(locked.style_json().ends_with(r#""problem":"invalid"}"#));
        assert!(locked.set_style("size", Some("14pt"), 0.0).is_err());
        assert!(!locked.can_undo());
    }

    #[test]
    fn follows_the_style_of_the_project() {
        let mut s = Session::from_markdown("One\n");
        assert!(s.set_default("size", Some("14pt")) && s.set_default("font", Some("Arial")));
        assert!(!s.set_default("size", Some("1000")) && !s.set_default("shape", None));
        assert!(s.set_default("size", Some("14pt")));
        let start = r#"{"font":"Arial","size":14,"#;
        assert!(s.style_json().starts_with(start));
        assert!(s.style_json().contains(r#""isDefault":true"#));
        assert!(!s.take_changes_json().contains(r#""style":true"#));
        assert_eq!(s.markdown(), "One\n");
        // Lexi's own default is a choice now; the project's is none.
        s.set_style("size", Some("12"), 0.0).unwrap();
        assert_eq!(s.markdown(), "---\nstyle:\n  size: 12pt\n---\n\nOne\n");
        s.set_style("size", Some("14pt"), 0.0).unwrap();
        assert_eq!(s.markdown(), "One\n");
        // What is there already is nothing to undo.
        s.set_style("indent", Some("0.2in"), 0.0).unwrap();
        assert!(s.undo().unwrap() && s.undo().unwrap() && !s.can_undo());
        // The file goes on following the project.
        assert!(s.set_default("size", None));
        assert!(s.style_json().contains(r#""size":12"#));
        assert_eq!(s.markdown(), "One\n");
    }

    #[test]
    fn changes_what_the_file_says_about_itself() {
        let text = "---\nx: 1\nlinks:\n  - to: '[[A]]' # first\n    kind: member of\n---\n\n[[B|b]] [[C#d]] [[#here]]\n\n- [[B]] [[E]]\n";
        let mut s = Session::from_markdown(text);
        assert_eq!(s.text_links(), ["B", "C", "E"]);
        assert_eq!(
            s.metadata_json(),
            concat!(
                r#"{"summary":null,"tags":[],"keywords":[],"names":[],"links":[{"target":"A","kind":"member of","note":null,"after":null,"until":null}],"fields":[],"history":[],"#,
                r#""unusable":[],"problem":null}"#
            )
        );
        s.set_summary("One\ntwo \n", 0.0).unwrap();
        assert!(s.take_changes_json().ends_with(r#""metadata":true}"#));
        let words = ["b", " a ", "B", ""].map(str::to_owned).to_vec();
        s.set_words("tags", words.clone(), 0.0).unwrap();
        s.set_words("keywords", words[1..2].to_vec(), 0.0).unwrap();
        s.add_link("B", None, 0.0).unwrap();
        s.change_links(&["A".into(), "C".into()], &Bond::default(), None, 0.0)
            .unwrap();
        assert!(s.set_words("names", Vec::new(), 0.0).is_err());
        let json = s.metadata_json();
        assert!(json.starts_with(
            r#"{"summary":"One\ntwo","tags":["b","a"],"keywords":["a"],"names":[],"links":[{"target":"A","kind":"member of","note":null,"after":null,"until":null},{"target":"B","kind":null,"note":null,"after":null,"until":null}]"#
        ), "{json}");
        s.change_links(&["A".into()], &Bond::of(Some("member of")), None, 0.0)
            .unwrap();
        assert!(!s.markdown().contains("member of") && s.markdown().contains("to: \"[[B]]\""));
        // Each is one step. Taking out what is not there is none.
        for _ in 0..5 {
            assert!(s.undo().unwrap());
        }
        assert!(!s.can_undo());
        assert_eq!(s.markdown(), text);

        let mut locked = Session::from_markdown("---\na: b: c\n---\n");
        assert!(locked.metadata_json().ends_with(r#""problem":"invalid"}"#));
        assert!(locked.set_summary("a", 0.0).is_err() && !locked.can_undo());
        let mut other = Session::from_markdown("---\ntags:\n  a: b\n---\n");
        assert!(other.metadata_json().contains(r#""unusable":["tags"]"#));
        assert!(other.set_words("tags", vec!["a".into()], 0.0).is_err());
        other.set_summary("a", 0.0).unwrap();
    }

    #[test]
    fn fills_in_the_form_of_an_entry() {
        let text = "---\nnames:\n  - name: Red\n    kind: nickname\n    underline: false\nfields:\n  Age: 43\n  Pets:\n    - cat\n---\n\nText\n";
        let mut s = Session::from_markdown(text);
        let json = s.metadata_json();
        assert!(
            json.contains(
                r#""names":[{"name":"Red","kind":"nickname","after":null,"until":null,"underline":"no"}]"#
            ),
            "{json}"
        );
        assert!(
            json.contains(r#""fields":[{"name":"Age","value":"43","groups":[]},{"name":"Pets","value":null,"groups":[]}]"#)
        );
        // The first name has only a kind, and stands before the others.
        let set = |s: &mut Session, all: &[(i32, [&str; 5])]| {
            let from: Vec<i32> = all.iter().map(|(from, _)| *from).collect();
            let texts = all.iter().flat_map(|(_, texts)| texts.map(str::to_owned));
            s.set_names(&from, &texts.collect::<Vec<_>>(), 0.0)
        };
        let rust = ["Rust", "nickname", "", "", "no"];
        let full = ["", "full name", "", "", ""];
        let mara = [" Mara ", "", "", "", ""];
        set(&mut s, &[(0, rust), (-1, mara), (-1, full)]).unwrap();
        let names = "names:\n  - kind: full name\n  - name: Rust\n    kind: nickname\n    underline: false\n  - name: Mara\n";
        assert!(s.markdown().contains(names), "{}", s.markdown());
        set(&mut s, &[(1, rust)]).unwrap();
        assert!(!s.markdown().contains("full name") && !s.markdown().contains("Mara"));
        assert!(s.markdown().contains("underline: false"));
        assert!(set(&mut s, &[(5, rust)]).is_err());
        assert!(s.set_names(&[], &["a".to_owned()], 0.0).is_err());
        // The name of the file can say only that.
        let plain = ["Rust", "nickname", "", "", ""];
        set(&mut s, &[(-1, ["", "", "", "", "no"]), (0, plain)]).unwrap();
        let names = "names:\n  - underline: false\n  - name: Rust\n    kind: nickname\n";
        assert!(s.markdown().contains(names), "{}", s.markdown());
        // One that says nothing any more goes at once, not only when it is written.
        set(&mut s, &[(0, [""; 5]), (1, plain)]).unwrap();
        assert!(!s.markdown().contains("underline"));
        let names = r#""names":[{"name":"Rust","kind":"nickname","after":null,"until":null,"underline":null}]"#;
        assert!(s.metadata_json().contains(names));

        s.set_field("Age", "44", 0.0).unwrap();
        s.set_field(" Role ", "Keeper\nof the light \n", 0.0)
            .unwrap();
        assert!(s.set_field("Pets", "dog", 0.0).is_err() && s.set_field(" ", "a", 0.0).is_err());
        assert!(s.rename_field("Age", "Role", 0.0).is_err());
        s.rename_field("Age", "Years", 0.0).unwrap();
        // Neither can one that Lexi cannot read get another name.
        assert!(s.rename_field("Pets", "Animals", 0.0).is_err());
        let fields =
            "fields:\n  Years: 44\n  Pets:\n    - cat\n  Role: |-\n    Keeper\n    of the light\n";
        assert!(s.markdown().contains(fields), "{}", s.markdown());
        s.set_field("Role", " ", 0.0).unwrap();
        assert!(!s.markdown().contains("Role"));
        while s.undo().unwrap() {}
        assert_eq!(s.markdown(), text);
    }

    #[test]
    fn has_groups_and_notes() {
        let text =
            "---\nlinks:\n  - to: '[[Tom]]'\n    kind: guards\nfields:\n  Age: 43\n---\n\nText\n";
        let mut s = Session::from_markdown(text);
        s.set_in_group("Outfits", 0, "Name", "Oilskins ", 0.0)
            .unwrap();
        s.set_in_group("Outfits", 0, "Head", "Hood", 0.0).unwrap();
        let outfits = r#"{"name":"Outfits","value":null,"groups":[[{"name":"Name","value":"Oilskins","groups":[]},{"name":"Head","value":"Hood","groups":[]}]]}"#;
        assert!(s.metadata_json().contains(outfits), "{}", s.metadata_json());
        assert!(s.set_in_group("Age", 0, "Name", "a", 0.0).is_err());
        assert!(s.set_in_group("Outfits", 3, "Name", "a", 0.0).is_err());
        s.drop_group("Outfits", 0, 0.0).unwrap();
        assert_eq!(s.markdown(), text);
        s.set_note(&["Tom".into()], &Bond::of(Some("guards")), "at night", 0.0)
            .unwrap();
        assert!(s.metadata_json().contains(r#""note":"at night""#));
        while s.undo().unwrap() {}
        assert_eq!(s.markdown(), text);
    }

    #[test]
    fn adds_the_headings_that_are_missing() {
        let texts = ["Background", "Traits"].map(str::to_owned);
        let mut s = Session::from_markdown("One\n\n### traits\n\nText\n");
        assert!(s.lacks_headings(&[1, 2], &texts));
        s.add_headings(&[1, 2], &texts, 0.0).unwrap();
        let after = "One\n\n### traits\n\nText\n\n# Background\n";
        assert_eq!(s.markdown(), after);
        assert!(!s.lacks_headings(&[1, 2], &texts));
        s.add_headings(&[1, 2], &texts, 0.0).unwrap();
        assert!(s.undo().unwrap() && !s.can_undo());
        // An empty page has no empty paragraph in front of them.
        let mut s = Session::from_markdown("");
        s.add_headings(&[1, 2], &texts, 0.0).unwrap();
        assert_eq!(s.markdown(), "# Background\n\n## Traits\n");
        s.insert_text("x", 0.0).unwrap();
        assert_eq!(s.markdown(), "# xBackground\n\n## Traits\n");
        while s.undo().unwrap() {}
        assert_eq!(s.markdown(), "");
    }

    #[test]
    fn counts_the_words() {
        let mut s = Session::from_markdown("One two\n\nThree\n");
        assert_eq!(s.words(), [3.0]);
        s.set_selection(1.0, 4.0, 2.0, 5.0).unwrap();
        assert_eq!(s.words(), [3.0, 2.0]);
        s.insert_text("a b c", 0.0).unwrap();
        s.take_changes_json();
        assert_eq!(s.words(), [4.0]);
    }

    #[test]
    fn names_are_checked() {
        let mut s = Session::from_text("ab").unwrap();
        s.set_selection(1.0, 0.0, 1.0, 2.0).unwrap();
        s.toggle_mark("bold", 0.0).unwrap();
        assert!(s.blocks_json().contains(r#""bold":true"#));
        assert!(s.toggle_mark("shiny", 0.0).is_err());
        s.set_block_kind("heading", 2, 0.0).unwrap();
        assert!(s.set_block_kind("heading", 7, 0.0).is_err());
        assert!(s.set_block_kind("raw", 0, 0.0).is_err());
        s.set_align("center", 0.0).unwrap();
        assert!(
            s.blocks_json()
                .contains(r#""kind":"heading","level":2,"align":"center""#)
        );
        assert!(s.set_align("middle", 0.0).is_err());
    }

    #[test]
    fn what_lexi_does_not_know_about_names_stays() {
        let text =
            "---\nnames:\n  - until: Book 1\n  - note: ask the owner\n  - name: Red\n---\n\nText\n";
        let mut s = Session::from_markdown(text);
        let texts = [
            "", "", "", "Book 1", "", "", "", "", "", "", "Red", "", "", "", "no",
        ];
        s.set_names(&[0, 1, 2], &texts.map(str::to_owned), 0.0)
            .unwrap();
        let expected = text.replace("- name: Red\n", "- name: Red\n    underline: false\n");
        assert_eq!(s.markdown(), expected);
    }

    #[test]
    fn tells_which_entries_a_block_mentions() {
        use lexi_core::keywords::{Keyword, Role};
        let s = Session::from_markdown("é😀 Mara and Voss\n\n***\n");
        let word = |text: &str, entry| Keyword {
            text: text.to_owned(),
            entry,
            role: Role::Name,
        };
        let words = Keywords::new([word("Mara", 0), word("Voss", 0), word("Voss", 2)]);
        let id = |i: usize| id_to_js(s.editor.document().blocks()[i].id());
        let all = [4.0, 8.0, 1.0, 0.0, 13.0, 17.0, 2.0, 0.0, 2.0];
        assert_eq!(s.mentions_in(id(0), &words, None), all);
        assert_eq!(
            s.mentions_in(id(0), &words, Some(0)),
            [13.0, 17.0, 1.0, 2.0]
        );
        assert!(s.mentions_in(id(1), &words, None).is_empty());
        assert!(s.mentions_in(99.0, &words, None).is_empty());
    }

    #[test]
    fn a_history_is_changed_in_steps() {
        let mut s = Session::from_markdown("One\n");
        s.set_field("Age", "31", 0.0).unwrap();
        s.set_past("Book 1", "Age", Some("24\n"), 0.0).unwrap();
        s.set_past_note("book 1", "Married", 0.0).unwrap();
        s.set_past("Book 2", "Secret", Some(""), 0.0).unwrap();
        let voss = ["Voss", "family name", "", "Book 1", ""].map(str::to_owned);
        s.set_names(&[-1], &voss, 0.0).unwrap();
        let json = s.metadata_json();
        let history = r#""history":[{"until":"Book 1","note":"Married","fields":[{"name":"Age","value":"24","groups":[]}]},{"until":"Book 2","note":null,"fields":[{"name":"Secret","value":"","groups":[]}]}]"#;
        assert!(json.contains(history), "{json}");
        let name = r#""names":[{"name":"Voss","kind":"family name","after":null,"until":"Book 1","underline":null}]"#;
        assert!(json.contains(name), "{json}");
        // The value from before goes along with a field.
        s.rename_field("Age", "Years", 0.0).unwrap();
        assert!(!s.markdown().contains("Age"));

        // Another name for the moment is no step, and no undo brings the old one back.
        let before = s.markdown();
        s.follow_moment("Book 1", "The storm");
        assert!(Session::explains_moment(
            &before,
            &s.markdown(),
            "Book 1",
            "The storm"
        ));
        assert!(!Session::explains_moment(
            &before,
            "One\n",
            "Book 1",
            "The storm"
        ));
        s.drop_past("the storm", 0.0).unwrap();
        s.undo().unwrap();
        assert!(s.markdown().contains("until: The storm\n    note: Married"));
        while s.undo().unwrap() {
            assert!(!s.markdown().contains("Book 1"));
        }
        assert_eq!(s.markdown(), "One\n");
        while s.redo().unwrap() {
            assert!(!s.markdown().contains("Book 1"));
        }
    }
}
