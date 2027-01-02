# Organization profile

Status: proposed by Claude, all questions answered by the owner on 2026-12-29 (section 5). Organizations are groups of people: governments, companies, divisions, departments, teams, echelons, guilds and others ([project summary](../PROJECT_SUMMARY.md)).

**As for characters** ([character.md](character.md)): the page is a profile made from the form, with the text of the file as notes; sections fold; all fields are free text; values used before are offered; own fields can be added; only what is filled in is written; history goes by moments; and changing a name asks the same questions. Only what differs is described here.

## 1. The form

| Section | Fields | Shown |
|---|---|---|
| **Names** | Name; others with "Add a name" (section 2) | Open |
| **Role** | Role (brief: what the organization does in the story) | Open |
| **Basic information** | Kind of organization, Purpose, Founded, Size, Reach | Open |
| **Identity** | Motto, Symbols, Colors, Clothing or uniform, Reputation | Folded |
| **How it works** | Structure, Joining, Rules, Customs, Resources | Folded |
| **Background** | History, Culture | Folded |
| – Ranks and positions | Any number, each a group with Name, Abbreviation, Addressed as, Duties, Insignia (section 3) | Folded |
| **Story** | Goal, Conflict, Secret | Folded |
| **History, own fields, relationships, metadata** | As for characters | |

**For longer texts** are History, Structure and Culture. (They were headings on the page until the owner made the page a profile, 2026-12-31. The sections they are in are Claude's choice.)

- **DO1. Leaders, members and seat** are relationships, not fields, so that they show on both sides.
- **DO2. Divisions, departments and teams** that matter get an entry of their own, with "part of". The structure field is for the rest.

## 2. Names

| Kind | Type | Example |
|---|---|---|
| Name | Primary; the name of the file | Harbor Guild |
| Official name | Alias | The Honorable Guild of Harbor Pilots |
| Short name | Alias | the Guild |
| Abbreviation | Alias | HGP |
| Nickname | Alias | the Lanterns |
| Name of the members | Alias, not found in texts until switched on (O3) | Guildsman |

## 3. Ranks for its members

The ranks and positions of an organization are offered as titles for the characters that are its members (owner's decision, O2). With the relationship "member of" the Harbor Guard, the kinds "formal rank", "rank abbreviation" and "addressed rank" offer the ranks of the Harbor Guard first, and then the lists of character.md. An invented army is thus described once, and in the Compendium itself.

- **DO3. Part of a larger organization:** a member of a team is also offered the ranks of the organizations that the team is part of.

**When a rank changes,** Lexi offers to update the characters that have it (owner's decision, O2). That holds for its name, its abbreviation and how it is addressed. The details are Claude's:

| Choice | For example | What happens |
|---|---|---|
| **Correct it everywhere** | You now like "Lamp Captain" better | The characters get the new rank, and so do linked words with it: "Lantern Captain Voss" becomes "Lamp Captain Voss" |
| **Keep the old rank too** | The Guard is reformed after Book 1 | The characters get the new rank, and keep the old one until that moment. The texts stay |
| **Leave the characters** | Only the description changes | They keep the rank as text |

- **DO4. A list first:** the window names the characters that have the rank, and each can be left out. They are the present and former members of the organization, and of those that are part of it, whose rank reads as the old one did.
- **DO5. Asked once,** when the field is left, and only if a character has the rank. All of it is one operation that can be undone, and it follows in open files.
- **DO6. A rank that is removed** stays with the characters that have it.
- **DO7. Built in step 5c,** with the other questions about names, because it needs the same window. Offering the ranks came in 5a. [M4_PLAN](../plans/M4_PLAN.md) 3.4 says how it was built.

```yaml
fields:
  Purpose: Keeps smugglers out of the harbor
  Ranks and positions:
    - Name: Lantern Captain
      Abbreviation: LCpt
      Addressed as: Captain
      Duties: Commands a watch of twelve
```

## 4. Relationships

In [relationships.md](relationships.md).

## 5. Questions for the owner

| # | Question | Claude's suggestion | Answer |
|---|---|---|---|
| O1 | Are the fields and headings right? | As listed | **As listed**, 2026-12-29 |
| O2 | Are the ranks of an organization offered to its members? | Yes. It is the place for ranks of your own, without packs | **Yes**, and when a rank changes, Lexi offers to update the characters that have it, 2026-12-29 |
| O3 | Is the name of the members found in texts? | Not until switched on, as with the people of a place (S3) | **Not until switched on**, 2026-12-29 |
