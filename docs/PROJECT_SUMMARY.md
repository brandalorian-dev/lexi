# Scope
Lexi is a desktop word processing program intended for substantial creative writing projects, such a series of novels or collection of inter-related works.
# Influences
## MS Word
Microsoft Word is the de facto standard for word processing programs, widely used by Windows users. Due to its ubiquitousness, using this program as the basis of core word processing functionality will allow new users of Lexi to become familiar with the tool more quickly.
* https://www.microsoft.com/en-us/microsoft-365/word
* https://support.microsoft.com/en-us/word/
## LibreOffice Writer
LibreOffice Writer is the most popular open source alternative to MS Word. The OpenDocument Text (.ODT) format allows for interoperability with several programs. 
* https://www.libreoffice.org/
* https://books.libreoffice.org/en/WG262/WG262.html
* https://github.com/LibreOffice/core
## Literature & Latte Scrivener
Scrivener is a word processing program built around creating a literature draft comprised of sub-text objects as well as research objects. This software provides most of the features desired for Lexi as a starting point.
* https://www.literatureandlatte.com/scrivener/overview
* https://www.literatureandlatte.com/docs/Scrivener_Manual-Win.pdf
## Obsidian
Obsidian is a note-taking application that works with Markdown files. Being able to link and visualize relationships between pieces of information is a desirable characteristic for Lexi. 
* https://obsidian.md/
* https://obsidian.md/help/
# Standards
## OpenDocument Format
The OpenDocument standard specifies the characteristics of an XML-based application-independent and platform-independent digital document file format, as well as the characteristics of software applications which read, write and process such documents. This standard is applicable to document authoring, editing, viewing, exchange and archiving, including text documents, spreadsheets, presentation graphics, drawings, charts and similar documents commonly used by personal productivity software applications.
* https://docs.oasis-open.org/office/OpenDocument/v1.4/OpenDocument-v1.4-part1-introduction.html
* https://docs.oasis-open.org/office/OpenDocument/v1.4/OpenDocument-v1.4-part2-packages.html
* https://docs.oasis-open.org/office/OpenDocument/v1.4/OpenDocument-v1.4-part3-schema.html
* https://docs.oasis-open.org/office/OpenDocument/v1.4/os/schemas/
* https://docs.oasis-open.org/office/OpenDocument/v1.4/OpenDocument-v1.4-part4-formula.html
* https://docs.oasis-open.org/office/OpenDocument/v1.4/errata01/OpenDocument-v1.4-errata01.html
## EPUB 3
EPUB® 3 defines a distribution and interchange format for digital publications and documents. The EPUB format provides a means of representing, packaging, and encoding structured and semantically enhanced web content — including HTML, CSS, SVG, and other resources — for distribution in a single-file container.
* https://www.w3.org/publishing/epub3/
* https://www.w3.org/TR/epub-33/
* https://www.w3.org/TR/epub-rs-33/
* https://github.com/w3c/epub-specs/
* https://github.com/w3c/epub-tests
# Features
* Single-user only (does not require concurrent collaboration)
* Runs local only and not in a web browser
* Free open source software
* Light/dark mode
## Project Explorer Pane
Project Explorer pane on the left-side to access project files in the main pane that uses a folder/file hierarchy. This pane will also be where folders and files are created, archived, or deleted.

The top-level project folder structure:
1. Publications
2. Compendium
3. Research
4. Archive
### Publications
This directory contains the text of published or to be published works. It consists of one or more sub-directories that group files of a specific manuscript together (such as a novel).
#### Manuscript
A manuscript directory groups text files into an ordered, compiled work. Given a name by the user.
* Break up a long work into smaller files (Scrivener-like)
* Reorder the smaller files to craft the narrative
* Compile main body contents to export to .EPUB, .ODT, .TXT, or .PDF format
### Compendium
This directory contains non-published material that pertains to the narrative.
* Define keywords that automatically link the file to manuscript word when used
* Ability to create relationships between project files
#### Settings
Settings handle periods (_e.g._ modern, futuristic, historical, _etc._) and locations (_e.g._ towns, cities, countries, or other areas).
#### Characters
Characters handle the people (or beings).
##### Major Characters
Major characters are the focus of the narrative, such as protagonists, antagonists, principals, and other recurring characters.
##### Minor Characters
Minor characters are background or non-recurring characters.
#### Organizations
Organizations handle groups of people, such as governments, companies, divisions, departments, teams, echelons, guilds, or any other groups.
#### Systems
Systems handle underlying processes, mechanics, or methods that provide substance to a work. Examples include, but are not limited to, supernatural/magic systems (_e.g._ water spell is effective against fire elementals), legal systems (_e.g._ against the law to program a robot to feel), social mores (_e.g._ women typically do not date men shorter than them), _etc._.  
#### Themes
Themes handle broader ideas pertaining to the work, in particular on how it may reach the reader. These can range from abstract concepts like the nature of good and evil to more concrete topics such as how to deal with loss of a loved one.
### Research
This directory contains the notes, extracts, websites, pictures, and other bits of research that may need to be referenced as a part of the work. This directory is more freeform than the other two.
### Archive
This directory contains old files that are no longer actively used by the project.
## Main Pane
### Text Editor
Text editor is expected to be Word/Writer-like.
* Vertical bar cursor for current text position (slow flash when idle)
* Change fonts and sizes for the current file (default Georgia 12pt)
* Per word bold and italics support
* Unicode character support
* Paragraph formatting
### Outline Viewer
Shows selected Publications directory contents in card format that shows the titles and abstract in order. Drag and drop to reorganize the narrative (also updates project explorer).
### Information Viewer
See Information Pane for more details. 
## Information Pane
Information Pane on the right-side to view supporting information.
### Metadata
* View/create links between files
* Assign settings, characters, keywords
* Write the abstract
### Vocabulary
* Built-in vocabulary viewer to help jump start ideas, like a thesaurus but organized topically
* Needs to read from a modular library of words that are built into a topical hierarchy.
* Clicking on word opens a description in the viewer that is populated with data from a selected online dictionary (e.g. dictionary.com or merriam-webster.com).
# Architectural Thoughts
Initial idea is to build the core of the program in Rust with a Tauri 2 frontend. Potentially have project files stored in Markdown format (like Obsidian) with a CSS style guide applied to make the text editor appear like MS Word/Writer. Potentially use LibreOffice Writer code from Github as a starting point. However, this proposed architecture can change based on other recommendations to achieve the requested features.

The vocabulary library may be best to do in YAML or JSON format to create datapacks for various lexicons. This is not intended to be edited by the Lexi application, only loaded for viewing. A separate tool might need to be created to create a library file.