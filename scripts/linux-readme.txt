Lexi @VERSION@ for Linux
====================

Lexi is a free, open-source word processor for creative writing projects, such
as a series of novels. This is an early version for trying out. Keep copies of
your writing somewhere else.


What it needs
-------------

A 64-bit Intel or AMD computer with a Linux desktop and WebKitGTK 4.1. It is
built and tested on Ubuntu 24.04; older systems will not run it. On Ubuntu:

    sudo apt install libwebkit2gtk-4.1-0


Starting it
-----------

There is no installer. Unpack the folder where you like, open a terminal in it
and run:

    ./lexi-app

You can also name what to open: a Markdown file, or the folder of a project.

To remove Lexi, delete the folder. Your projects are ordinary folders of
Markdown files and stay where you made them. Lexi's own settings, and copies
of text that was not saved yet, are in
~/.local/share/io.github.brandalorian-dev.lexi


What works
----------

- Projects: a folder with your manuscripts, notes and research, shown in the
  Explorer, where you create, rename, reorder, move, archive and delete files
- Writing: the usual formatting, find and replace in a file, tabs, two files
  side by side, a focus mode and a word count
- Saving by itself, and bringing back unsaved text after a crash


What is not finished
--------------------

- Links between files, and forms for characters, settings and so on
- Search in the whole project, spelling, and earlier versions of a file
- Export to EPUB, ODT or PDF, and import from Word or ODT
- Lists, tables and pictures: Lexi shows that they are there and keeps them as
  they are, but you cannot edit them
- Some input methods for other languages have been tried only a little


If something is wrong
---------------------

- If the window is slow on a computer with a graphics card, try
  LEXI_GPU=1 ./lexi-app
- Please report problems at https://github.com/brandalorian-dev/lexi/issues


Licenses
--------

Lexi is licensed under the Apache License 2.0 (LICENSE, NOTICE). The licenses
of the libraries and the font in it are in THIRD-PARTY-NOTICES.txt.
