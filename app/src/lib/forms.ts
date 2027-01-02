// The forms of the entries of the Compendium, as the owner has decided them (docs/profiles):
// their sections and fields, each with an example for when it is empty. The page of an entry is
// made from them (profile.ts).

/** The forms, as `Form::key` in lexi-project names them. */
export type FormKey = "major" | "minor" | "referenced" | "place" | "period" | "organization" | "system" | "theme";

export interface FormField {
  readonly name: string;
  /** An example. */
  readonly hint: string;
  /** What is offered in a list. Anything else can be written too. */
  readonly choices?: readonly string[];
  /** It holds any number of lines, each in a field of its own: what one of them is called. */
  readonly one?: string;
  /** It is for a text of some length. */
  readonly long?: true;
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

/** The fields of a section by their names: each an example, or what else there is to say. */
type Fields = Readonly<Record<string, string | Omit<FormField, "name">>>;

const fields = (all: Fields): FormField[] =>
  Object.entries(all).map(([name, field]) => (typeof field === "string" ? { name, hint: field } : { name, ...field }));

const long = (hint: string) => ({ hint, long: true }) as const;
const lines = (one: string, hint: string) => ({ hint, one }) as const;

function section(name: string, all: Fields, open = true): FormSection {
  return { name, fields: fields(all), open };
}

const inner = (name: string, all: Fields, open = false): FormSection => ({ ...section(name, all, open), inner: true });

function groups(name: string, one: string, all: Readonly<Record<string, string>>, open = false): FormSection {
  return { name, fields: [], open, inner: true, groups: { field: name, one, fields: fields(all) } };
}

const role = (what: string): FormSection => section("Role", { Role: what });

// The examples are the owner's (2026-12-31 and 2027-01-01).
const CHARACTER = {
  Role: "Protagonist, antagonist, deuteragonist, love interest, mentor, comic relief, ally, enemy, etc.",
  Personality: "Summarize personality",
  Appearance: "Tall and weathered, casually dressed",
} as const;

const MAJOR: readonly FormSection[] = [
  role(CHARACTER.Role),
  section("Basic information", {
    Gender: { hint: "Gender", choices: ["Female", "Male", "Non-binary", "Transgender", "Agender"] },
    Age: "24, about forty, early 50s",
    Race: "Human",
    Ethnicity: "Hispanic",
    Nationality: "Colombian",
    Pronouns: "she/her, he/him, they/them, xe/xem, etc.",
    "Date of birth": "15 March",
    Occupation: "Farmer",
  }),
  section("Personality", {
    Personality: CHARACTER.Personality,
    Traits: lines("Trait", "Openness, conscientiousness, extraversion, agreeableness, neuroticism"),
  }),
  inner(
    "Cognition",
    {
      Cognition: long("Summarize how the character perceives reality"),
      // These three examples are Claude's.
      Morality: long("Never lies, but leaves things out"),
      Desires: lines("Desire", "To be forgiven by her brother"),
      Fears: lines("Fear", "To end up alone, as her mother did"),
    },
    true,
  ),
  section(
    "Voice",
    {
      "Way of speaking": "Short sentences, never swears",
      "Habits and gestures": lines("Habit or gesture", "Bites her lower lip when she's nervous"),
    },
    false,
  ),
  section("Appearance", { Appearance: CHARACTER.Appearance }),
  inner("Face", {
    "Overall shape": "Angular with high cheek bones",
    "Hair style": "A loose braid",
    "Hair color": "Red, going gray",
    "Eye color": "Blue",
    "Eye shape": "Almond",
    "Nose size": "Small",
    "Nose shape": "Button nose",
    "Mouth shape": "Wide",
    "Facial hair style": "Full beard",
    "Facial hair color": "Black",
  }),
  inner("Body", {
    Height: "5'7\"",
    Weight: "140 lbs",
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
  section("Background", { Background: long("What happened before the story") }),
  // The examples are Claude's.
  section("Knowledge, skills, and abilities", {
    Knowledge: lines("Knowledge", "Knows every current between the islands"),
    Skills: lines("Skill", "Picks locks"),
    Abilities: lines("Ability", "Remembers every face she has seen"),
  }),
  section(
    "Story",
    {
      Goals: lines("Goal", "To raise enough money to keep her family's farm"),
      Conflicts: lines("Conflict", "Her brother wants to sell the farm to a corporation"),
      Secrets: lines("Secret", "She is a talented singer but stopped singing after her father died"),
    },
    false,
  ),
];

const MAJOR_FIELDS = new Map(MAJOR.flatMap((s) => s.fields).map((field) => [field.name, field] as const));

const MINOR: readonly FormSection[] = [
  role(CHARACTER.Role),
  section("Personality", { Personality: CHARACTER.Personality }),
  section("Appearance", { Appearance: CHARACTER.Appearance }),
];

/** Whether it is the short form of a character, which can take any field of the long one. */
export const isShort = (form: FormKey): boolean => form === "minor" || form === "referenced";

const FORMS: Readonly<Record<FormKey, readonly FormSection[]>> = {
  major: MAJOR,
  minor: MINOR,
  referenced: MINOR,
  place: [
    role("Where the story begins and ends"),
    section("Basic information", {
      "Kind of place": "Port town",
      Location: "On the gray coast, a day north of the capital",
      Size: "An hour from wall to wall",
      Population: "Nine thousand, more in summer",
    }),
    section("Impression", {
      Appearance: "Slate roofs above a crowded harbor",
      Mood: "Watchful",
      Description: long("What someone sees who comes here for the first time"),
    }),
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
        "Daily life": long("A day here, from morning to night"),
      },
      false,
    ),
    groups("Landmarks", "Landmark", {
      Name: "The old light",
      Appearance: "A white tower with a black top",
      "What happens there": "Mara keeps watch",
    }),
    section("Background", { History: long("How it became what it is") }, false),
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
    section("Overview", { Overview: long("What this time is known for") }),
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
        "Daily life": long("How an ordinary day goes"),
      },
      false,
    ),
    groups("Events", "Event", {
      Name: "The night of the storm",
      When: "In the third winter",
      "What happened": "Four ships were lost",
    }),
    section("Background", { "What came before": long("How it came to this") }, false),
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
        Structure: long("Five watches, each with a captain"),
        Joining: "A year as an apprentice",
        Rules: "Never leave a post before relief comes",
        Customs: "A bell for every lost ship",
        Resources: "Two cutters and the tolls",
      },
      false,
    ),
    section(
      "Background",
      { History: long("How it began, and what has changed"), Culture: long("What its members believe and how they treat each other") },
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
        "How it works": long("What happens, step by step"),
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
      "Background",
      {
        "Origin and history": long("Who found or made it, and what has changed"),
        "Effects on daily life": long("What it makes easier or harder for ordinary people"),
        "Open questions": long("What you have not decided yet"),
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
    section(
      "Thoughts",
      {
        Thoughts: long("What you think about it yourself"),
        "Examples from other works": long("Books, films and songs that are about it"),
      },
      false,
    ),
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

/** A field that the form does not have: a minor character can have those of a major one. */
export function otherField(form: FormKey, name: string): FormField {
  return (isShort(form) ? MAJOR_FIELDS.get(name) : undefined) ?? { name, hint: "" };
}

/** The sections by which the page of an entry is laid out. */
export function profileSections(form: FormKey): readonly FormSection[] {
  return isShort(form) ? MAJOR : FORMS[form];
}

/** The lines of a field that has one or more, without empty ones. */
export function linesOf(text: string): string[] {
  return text.split("\n").map((line) => line.trim()).filter((line) => line !== "");
}

/** The fields that "Add a field" offers besides those of other entries. */
export function moreFields(form: FormKey): string[] {
  if (!isShort(form)) return [];
  const own = new Set(names(MINOR));
  return names(MAJOR).filter((name) => !own.has(name));
}

/** All fields of these sections, with those that hold groups. */
export function names(sections: readonly FormSection[]): string[] {
  return sections.flatMap((s) => [...s.fields.map((f) => f.name), ...(s.groups ? [s.groups.field] : [])]);
}
