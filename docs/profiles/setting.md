# Setting profile

Status: proposed by Claude, all questions answered by the owner on 2026-12-29 (section 5). It covers places and periods, as the [project summary](../PROJECT_SUMMARY.md) describes settings: towns, cities, countries and other areas; modern, futuristic, historical times.

**As for characters** ([character.md](character.md)): the page is a profile made from the form, with the text of the file as notes; sections fold; all fields are free text; values used before are offered; own fields can be added; only what is filled in is written; history goes by moments; and changing a name asks the same questions. Only what differs is described here.

## 1. Places and periods

A town and a century have little in common, so they get a folder and a form each (owner's decision, S1). As with Major and Minor characters, the folder decides:

```
Compendium/
  Settings/
    Places/
    Periods/
```

- **DS1. What is directly in `Settings`** is treated as a place, so files of existing projects stay where they are.
- **DS2. The two folders are fixed,** like the others of the Compendium. This changes the list in [ADR-0014](../adr/0014-project-format.md) and goes into ADR-0019.

## 2. The forms

### 2.1 Place

| Section | Fields | Shown |
|---|---|---|
| **Names** | Name; others with "Add a name" (section 3) | Open |
| **Role** | Role (brief: what the place does in the story) | Open |
| **Basic information** | Kind of place, Location, Size, Population | Open |
| **Impression** | Appearance (brief), Mood, Description | Open |
| – Senses | Sights, Sounds, Smells, Light, Touch and temperature | Folded |
| **Nature** | Landscape, Climate, Plants and animals | Folded |
| **People** | Government, Economy, Customs, Languages, Dangers, Daily life | Folded |
| – Landmarks | Any number, each a group with Name, Appearance, What happens there | Folded |
| **Background** | History | Folded |
| **Story** | Conflict, Secret | Folded |
| **History, own fields, relationships, metadata** | As for characters | |

**For longer texts** are Description, History and Daily life. (They were headings on the page until the owner made the page a profile, 2026-12-31. The sections they are in are Claude's choice.)

### 2.2 Period

| Section | Fields | Shown |
|---|---|---|
| **Names** | Name; others with "Add a name" | Open |
| **Role** | Role (brief) | Open |
| **Basic information** | Kind of period, Begins, Ends, Calendar | Open |
| **Overview** | Overview | Open |
| **Life** | Technology, Government, Society, Beliefs, Clothing, Food, Money, Travel, Speech, Daily life | Folded |
| – Events | Any number, each a group with Name, When, What happened | Folded |
| **Background** | What came before | Folded |
| **Story** | Mood, Conflict | Folded |
| **History, own fields, relationships, metadata** | As for characters | |

**For longer texts** are Overview, What came before and Daily life, as for places.

- **DS3. A landmark or event** that matters more than a few lines gets an entry of its own, with "part of" as its relationship. Those in the groups are not found in texts.
- **DS4. Places within places** (a room, a house, a town, a country) are entries with "part of", not folders. Folders are only for order.
- **DS5. A period and a moment** are different things: a period is described, a moment says when something held. If both have the same name, such as "The war", the moment leads to the entry.

## 3. Names

| Kind | Type | Example |
|---|---|---|
| Name | Primary; the name of the file | Port Merrow |
| Official name | Alias | The Free City of Port Merrow |
| Short name | Alias | Merrow |
| Local name | Alias | What people who live there say |
| Nickname | Alias | The Gray Harbor |
| Abbreviation | Alias | PM |
| Name of the people | Alias, not found in texts until switched on (S3) | Merrowers |

Former names are names with a moment (character.md 2.4). Own kinds can be made, also from patterns: "Kingdom of {name}".

## 4. Relationships

In [relationships.md](relationships.md).

## 5. Questions for the owner

| # | Question | Claude's suggestion | Answer |
|---|---|---|---|
| S1 | Places and periods: (a) a folder and a form each; (b) one form with sections for both | (a). It follows your rule that the folder decides the type, and each form stays short | **(a)**, 2026-12-29 |
| S2 | Are the fields and headings right? | As listed | **As listed**, 2026-12-29 |
| S3 | Is the name of the people, such as "Londoner", found in texts? | Not until switched on for a place. It usually means a person, not the place | **Not until switched on**, 2026-12-29 |
