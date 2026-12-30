// The forms of the entries of the Compendium, as the owner has decided them (docs/profiles):
// their sections and fields, each with an example for when it is empty.

/** The forms, as `Form::key` in lexi-project names them. */
export type FormKey = "major" | "minor" | "place" | "period" | "organization" | "system" | "theme";

export interface FormField {
  readonly name: string;
  /** An example. */
  readonly hint: string;
}

/** Any number of groups, each with these fields. The first is what a group is called. */
export interface FormGroups {
  /** The field that holds them. */
  readonly field: string;
  /** What one is called. */
  readonly one: string;
  readonly fields: readonly FormField[];
}

export interface FormSection {
  readonly name: string;
  readonly fields: readonly FormField[];
  readonly groups?: FormGroups;
  /** It shows its fields until the user folds it. */
  readonly open: boolean;
  /** It stands under the one before it that is not inner. */
  readonly inner?: true;
}

const fields = (all: Readonly<Record<string, string>>): FormField[] =>
  Object.entries(all).map(([name, hint]) => ({ name, hint }));

function section(name: string, all: Readonly<Record<string, string>>, open = true): FormSection {
  return { name, fields: fields(all), open };
}

const inner = (name: string, all: Readonly<Record<string, string>>): FormSection => ({ ...section(name, all, false), inner: true });

function groups(name: string, one: string, all: Readonly<Record<string, string>>, open = false): FormSection {
  return { name, fields: [], open, inner: true, groups: { field: name, one, fields: fields(all) } };
}

const role = (what: string): FormSection => section("Role", { Role: what });

const MAJOR: readonly FormSection[] = [
  role("The protagonist. She finds out who put out the light"),
  section("Basic information", {
    Gender: "Woman",
    Age: "About forty",
    Race: "Human",
    Pronouns: "she/her",
    "Date of birth": "3 March, in the year of the flood",
    Occupation: "Lighthouse keeper",
  }),
  section("Personality", { Personality: "Stubborn, dry, loyal to a fault" }),
  section(
    "Voice",
    { "Way of speaking": "Short sentences, never swears", "Habits and gestures": "Turns the brass key when she lies" },
    false,
  ),
  section("Appearance", { Appearance: "Tall and weathered, dressed for rain" }),
  inner("Face", {
    "Overall shape": "Oval",
    "Hair style": "A loose braid",
    "Hair color": "Red, going gray",
    "Eye color": "Gray",
    "Eye shape": "Almond",
    "Nose size": "Small",
    "Nose shape": "Broken once",
    "Mouth shape": "Wide",
    "Facial hair style": "Full beard",
    "Facial hair color": "Black",
  }),
  inner("Body", {
    Height: "5'7\"",
    Weight: "140 pounds",
    Build: "Wiry",
    "Skin tone": "Tanned",
    "Distinguishing characteristics": "A scar across the left palm",
  }),
  groups("Outfits", "Outfit", {
    Name: "Dress uniform",
    Head: "Cap with a silver badge",
    Neck: "White scarf",
    Torso: "Blue coat, one button missing",
    Arms: "Captain's stripes",
    Hands: "Leather gloves",
    Waist: "Belt with a lantern hook",
    Legs: "Gray trousers",
    Feet: "Sea boots",
    Accessories: "Brass key on a chain",
    "Worn when": "Inspections",
  }),
  section(
    "Story",
    {
      Goal: "To keep the light burning",
      Conflict: "Her brother wants the harbor dark",
      Secret: "She was not at her post that night",
    },
    false,
  ),
];

const FORMS: Readonly<Record<FormKey, readonly FormSection[]>> = {
  major: MAJOR,
  minor: [
    role("Sells Mara the map"),
    section("Personality", { Personality: "Cheerful, forgets names" }),
    section("Appearance", { Appearance: "Round face, ink on every finger" }),
  ],
  place: [
    role("Where the story begins and ends"),
    section("Basic information", {
      "Kind of place": "Port town",
      Location: "On the gray coast, a day north of the capital",
      Size: "An hour from wall to wall",
      Population: "Nine thousand, more in summer",
    }),
    section("Impression", { Appearance: "Slate roofs above a crowded harbor", Mood: "Watchful" }),
    inner("Senses", {
      Sights: "Lanterns on every mast",
      Sounds: "Gulls and ropes",
      Smells: "Tar and smoked fish",
      Light: "Low and yellow",
      "Touch and temperature": "Damp wool, cold iron",
    }),
    section(
      "Nature",
      { Landscape: "Cliffs with one gap", Climate: "Fog until noon", "Plants and animals": "Sea grass, seals" },
      false,
    ),
    section(
      "People",
      {
        Government: "A council of pilots",
        Economy: "Fishing and tolls",
        Customs: "Nobody whistles on the pier",
        Languages: "Coastal, some trade talk",
        Dangers: "The current below the rocks",
      },
      false,
    ),
    groups("Landmarks", "Landmark", {
      Name: "The old light",
      Appearance: "A white tower with a black top",
      "What happens there": "Mara keeps watch",
    }),
    section("Story", { Conflict: "The harbor is silting up", Secret: "The light was put out from inside" }, false),
  ],
  period: [
    role("The years that everybody would rather forget"),
    section("Basic information", {
      "Kind of period": "War",
      Begins: "With the fall of the bridge",
      Ends: "With the treaty of Port Merrow",
      Calendar: "Years are counted from the flood",
    }),
    section(
      "Life",
      {
        Technology: "Sail, first steam engines",
        Government: "Regents rule for a child king",
        Society: "Guilds above, dockhands below",
        Beliefs: "The sea takes and gives back",
        Clothing: "Long coats, high collars",
        Food: "Barley, smoked fish",
        Money: "Silver marks",
        Travel: "By ship, or on foot",
        Speech: "Formal, titles always",
      },
      false,
    ),
    groups("Events", "Event", {
      Name: "The night of the storm",
      When: "In the third winter",
      "What happened": "Four ships were lost",
    }),
    section("Story", { Mood: "Hungry and proud", Conflict: "The old families against the guilds" }, false),
  ],
  organization: [
    role("Stands between Mara and the truth"),
    section("Basic information", {
      "Kind of organization": "Guild",
      Purpose: "Keeps smugglers out of the harbor",
      Founded: "After the great fire",
      Size: "Sixty pilots",
      Reach: "The whole coast",
    }),
    section(
      "Identity",
      {
        Motto: "No ship in the dark",
        Symbols: "A lantern over a wave",
        Colors: "Blue and silver",
        "Clothing or uniform": "Blue coats",
        Reputation: "Honest, but slow",
      },
      false,
    ),
    section(
      "How it works",
      {
        Structure: "Five watches, each with a captain",
        Joining: "A year as an apprentice",
        Rules: "Never leave a post before relief comes",
        Customs: "A bell for every lost ship",
        Resources: "Two cutters and the tolls",
      },
      false,
    ),
    groups("Ranks and positions", "Rank or position", {
      Name: "Lantern Captain",
      Abbreviation: "LCpt",
      "Addressed as": "Captain",
      Duties: "Commands a watch of twelve",
      Insignia: "A silver lantern",
    }),
    section(
      "Story",
      { Goal: "To control the harbor", Conflict: "The council wants its tolls", Secret: "The founder was a smuggler" },
      false,
    ),
  ],
  system: [
    role("Makes the voyage possible, and its price terrible"),
    section("Basic information", {
      "Kind of system": "Magic",
      "In short": "Whoever knows the name of a wind can call it, once",
      Origin: "Learned from the first sailors",
    }),
    section(
      "How it works",
      {
        Source: "The wind itself",
        "Who can use it": "Anyone born at sea",
        "Who is bound by it": "Every ship that uses it",
        "Learning it": "Years with a wind caller",
      },
      false,
    ),
    groups(
      "Rules",
      "Rule",
      {
        Name: "Water beats fire",
        "What it says": "A fire called by magic goes out in water",
        Exceptions: "Not dragon fire",
        Consequences: "The caster is exhausted",
      },
      true,
    ),
    section(
      "Limits",
      {
        Limits: "Not on land",
        Costs: "A year of memory",
        Weaknesses: "Iron breaks it",
        "Who enforces it": "The Harbor Guild",
      },
      false,
    ),
    section(
      "Story",
      {
        Conflict: "The guild wants to forbid it",
        Secret: "The winds have begun to answer",
        "What the characters get wrong about it": "They think that it is free",
      },
      false,
    ),
  ],
  theme: [
    section("The idea", {
      Question: "Can one keep a light for people who want the dark?",
      Answer: "Yes, but not alone",
      "Opposite view": "The dark protects, too",
    }),
    section("For the reader", {
      "What the reader should feel": "Unease, then relief",
      "What the reader should take away": "Loyalty needs a limit",
    }),
    section("In the story", {
      "How it shows": "Lamps that go out",
      "How it develops": "From duty to choice",
    }),
    groups("Motifs", "Motif", {
      Name: "The unlit lamp",
      Meaning: "A promise not kept",
      "Where it appears": "In the first and the last chapter",
    }),
  ],
};

export function sectionsOf(form: FormKey): readonly FormSection[] {
  return FORMS[form];
}

const GROUPS = new Map(
  Object.values(FORMS)
    .flat()
    .flatMap(({ groups }) => (groups ? [[groups.field, groups] as const] : [])),
);

/**
 * The groups of a field as they show: for each its place in the file, which has `count` of
 * them, or null for an empty one that is not in the file. `empty` says where those stand.
 */
export function groupPlaces(count: number, empty: readonly number[]): Array<number | null> {
  const left = new Set(empty);
  const places: Array<number | null> = [];
  let next = 0;
  while (next < count || left.size > 0) {
    if (left.delete(places.length)) places.push(null);
    else if (next < count) places.push(next++);
    else {
      // The file has fewer than before.
      places.push(...Array.from(left, () => null));
      break;
    }
  }
  return places;
}

/** What the groups in a field have, in whichever form that is. */
export function groupsCalled(field: string): FormGroups | null {
  return GROUPS.get(field) ?? null;
}

const HINTS = new Map(
  MAJOR.flatMap((s) => s.fields).map(({ name, hint }) => [name, hint] as const),
);

/** An example for a field that a minor character has from the form of the major ones. */
export function hintFor(form: FormKey, field: string): string {
  return form === "minor" || form === "major" ? (HINTS.get(field) ?? "") : "";
}

/** The fields that "Add a field" offers besides those of other entries. */
export function moreFields(form: FormKey): string[] {
  if (form !== "minor") return [];
  const own = new Set(names(FORMS.minor));
  return names(MAJOR).filter((name) => !own.has(name));
}

/** All fields of these sections, with those that hold groups. */
export function names(sections: readonly FormSection[]): string[] {
  return sections.flatMap((s) => [...s.fields.map((f) => f.name), ...(s.groups ? [s.groups.field] : [])]);
}
