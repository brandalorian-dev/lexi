// Titles and ranks that the form of a character offers as examples (docs/profiles/character.md,
// sections 3.2 and 8). Any other can be typed in.

import { isCurrent, type NameEntry } from "./names";

export const FORMAL_RANK = "formal rank";
export const ABBREVIATION = "rank abbreviation";
export const ADDRESSED = "addressed rank";

/** A rank of an organization of the project (`RankData` in app/src-tauri), or an example. */
export interface Rank {
  readonly name: string;
  readonly abbreviation: string | null;
  /** Null if the rank is addressed as it is, or it is not known how. */
  readonly addressedAs: string | null;
  /** The organization that has it. */
  readonly from: string;
}

const list = (text: string): string[] => text.split(",").map((word) => word.trim());

const EXAMPLES: Readonly<Record<string, readonly string[]>> = {
  "generational suffix": list("Sr., Jr., II, III, IV, V"),
  "honorific prefix": list("Mr., Ms., Mrs., Miss, Mx., Dr., Prof., Rev., Hon., Sir, Dame"),
  "honorific suffix": list("-san, -sama, -kun, -chan, -sensei, -senpai, -dono"),
  "professional qualifications": list("PhD, MD, DO, PharmD, DDS, RN, NP, PA, PE, CPA, PMP, CISSP, Esq."),
  "government title": list(
    "President, Vice President, Secretary, Prime Minister, Minister, Senator, Congressman, Congresswoman, " +
      "Parliamentarian, Chancellor, Consul, Ambassador, Governor, Mayor",
  ),
  "royal or noble title": list(
    "Emperor, Empress, King, Queen, Prince, Princess, Duke, Duchess, Marquess, Marchioness, Earl, Viscount, " +
      "Viscountess, Count, Countess, Baron, Baroness, Lord, Lady",
  ),
  "form of address": list(
    "Your Royal Highness, His Royal Highness, Her Royal Highness, Your Majesty, His Majesty, Her Majesty, Your Grace",
  ),
  [ADDRESSED]: list(
    "Seaman, Airman, Specialist, Private, Corporal, Sergeant, Petty Officer, Chief, Warrant Officer, Lieutenant, " +
      "Captain, Major, Colonel, Commander, General, Admiral",
  ),
  "law enforcement title": list("Officer, Agent, Sheriff, Deputy, Judge, Counselor, Detective, Inspector, Marshal"),
  "religious title": list("Father, Mother, Brother, Sister, Pastor, Rabbi, Imam, Bishop"),
};

const COMMISSIONED =
  "Second Lieutenant (2nd Lt), First Lieutenant (1st Lt), Captain (Capt), Major (Maj), Lieutenant Colonel (Lt Col), " +
  "Colonel (Col), Brigadier General (Brig Gen), Major General (Maj Gen), Lieutenant General (Lt Gen), General (Gen)";
const AT_SEA =
  "Ensign (ENS), Lieutenant (Junior Grade) (LTJG), Lieutenant (LT), Lieutenant Commander (LCDR), Commander (CDR), " +
  "Captain (CAPT), Rear Admiral (Lower Half) (RDML), Rear Admiral (RADM), Vice Admiral (VADM), Admiral (ADM)";
const SAILORS =
  "Seaman Recruit (SR), Seaman Apprentice (SA), Seaman (SN), Petty Officer Third Class (PO3), " +
  "Petty Officer Second Class (PO2), Petty Officer First Class (PO1), Chief Petty Officer (CPO), " +
  "Senior Chief Petty Officer (SCPO), Master Chief Petty Officer (MCPO)";
const SERGEANTS = "Technical Sergeant (TSgt), Master Sergeant (MSgt), Senior Master Sergeant (SMSgt), Chief Master Sergeant (CMSgt)";

/** The ranks of the United States, from the lowest to the highest. */
const SERVICES: ReadonlyArray<readonly [service: string, ranks: string]> = [
  [
    "Army",
    "Private (PV1), Private (PV2), Private First Class (PFC), Specialist (SPC), Corporal (CPL), Sergeant (SGT), " +
      "Staff Sergeant (SSG), Sergeant First Class (SFC), Master Sergeant (MSG), First Sergeant (1SG), " +
      "Sergeant Major (SGM), Command Sergeant Major (CSM), Warrant Officer 1 (WO1), Chief Warrant Officer 2 (CW2), " +
      "Chief Warrant Officer 3 (CW3), Chief Warrant Officer 4 (CW4), Chief Warrant Officer 5 (CW5), " +
      "Second Lieutenant (2LT), First Lieutenant (1LT), Captain (CPT), Major (MAJ), Lieutenant Colonel (LTC), " +
      "Colonel (COL), Brigadier General (BG), Major General (MG), Lieutenant General (LTG), General (GEN)",
  ],
  [
    "Marine Corps",
    "Private (Pvt), Private First Class (PFC), Lance Corporal (LCpl), Corporal (Cpl), Sergeant (Sgt), " +
      "Staff Sergeant (SSgt), Gunnery Sergeant (GySgt), Master Sergeant (MSgt), First Sergeant (1stSgt), " +
      "Master Gunnery Sergeant (MGySgt), Sergeant Major (SgtMaj), Warrant Officer 1 (WO), " +
      "Chief Warrant Officer 2 (CWO2), Chief Warrant Officer 3 (CWO3), Chief Warrant Officer 4 (CWO4), " +
      "Chief Warrant Officer 5 (CWO5), Second Lieutenant (2ndLt), First Lieutenant (1stLt), Captain (Capt), " +
      "Major (Maj), Lieutenant Colonel (LtCol), Colonel (Col), Brigadier General (BGen), Major General (MajGen), " +
      "Lieutenant General (LtGen), General (Gen)",
  ],
  [
    "Navy",
    `${SAILORS}, Warrant Officer 1 (WO1), Chief Warrant Officer 2 (CWO2), Chief Warrant Officer 3 (CWO3), ` +
      `Chief Warrant Officer 4 (CWO4), Chief Warrant Officer 5 (CWO5), ${AT_SEA}`,
  ],
  [
    "Coast Guard",
    `${SAILORS}, Chief Warrant Officer 2 (CWO2), Chief Warrant Officer 3 (CWO3), Chief Warrant Officer 4 (CWO4), ${AT_SEA}`,
  ],
  [
    "Air Force",
    "Airman Basic (AB), Airman (Amn), Airman First Class (A1C), Senior Airman (SrA), Staff Sergeant (SSgt), " +
      `${SERGEANTS}, Warrant Officer 1 (WO1), Chief Warrant Officer 2 (CW2), Chief Warrant Officer 3 (CW3), ` +
      `Chief Warrant Officer 4 (CW4), Chief Warrant Officer 5 (CW5), ${COMMISSIONED}`,
  ],
  [
    "Space Force",
    "Specialist 1 (Spc1), Specialist 2 (Spc2), Specialist 3 (Spc3), Specialist 4 (Spc4), Sergeant (Sgt), " +
      `${SERGEANTS}, ${COMMISSIONED}`,
  ],
];

/** How ranks are addressed that are not addressed as they are. */
function addressedAs(name: string, service: string): string | null {
  const flies = service === "Air Force" || service === "Space Force";
  if (/^Seaman ./.test(name)) return "Seaman";
  if (/^(Airman .|Senior Airman)/.test(name)) return "Airman";
  if (/^Specialist \d/.test(name)) return "Specialist";
  if (name === "Private First Class") return "Private";
  if (name === "Command Sergeant Major") return "Sergeant Major";
  if (service === "Army" && /^(Staff Sergeant|Sergeant First Class|Master Sergeant)$/.test(name)) return "Sergeant";
  if (flies && name === "Chief Master Sergeant") return "Chief";
  if (flies && /^(Staff|Technical|Master|Senior Master) Sergeant$/.test(name)) return "Sergeant";
  if (/^Petty Officer ./.test(name)) return "Petty Officer";
  if (/Chief Petty Officer$/.test(name)) return name.replace(" Petty Officer", "");
  if (name === "Warrant Officer 1") return "Warrant Officer";
  if (/^Chief Warrant Officer/.test(name)) return "Chief";
  if (/^((First|Second) Lieutenant|Lieutenant \(.*)$/.test(name)) return "Lieutenant";
  if (name === "Lieutenant Commander") return "Commander";
  if (name === "Lieutenant Colonel") return "Colonel";
  if (/^(Brigadier|Major|Lieutenant) General$/.test(name)) return "General";
  if (/^(Rear|Vice) Admiral/.test(name)) return "Admiral";
  return null;
}

const RANKS: readonly Rank[] = SERVICES.flatMap(([from, ranks]) =>
  list(ranks).map((text) => {
    const [, name = text, abbreviation = null] = /^(.*) \(([^()]*)\)$/.exec(text) ?? [];
    return { name, abbreviation, addressedAs: addressedAs(name, from), from };
  }),
);

/** A text that is offered, and what is said about it. */
export interface Offer {
  readonly text: string;
  readonly about: string;
}

/** A rank as it is offered: with its abbreviation, which tells some of them apart. */
const rankText = ({ name, abbreviation }: Rank): string => (abbreviation ? `${name} (${abbreviation})` : name);

/**
 * What can be chosen for a kind of name: the ranks of the character's organizations first,
 * then what other characters have, then the examples.
 */
export function offersFor(kind: string, own: readonly Rank[], used: readonly string[]): Offer[] {
  const offers = new Map<string, string[]>();
  const add = (text: string | null, about: string): void => {
    if (text === null) return;
    const known = offers.get(text);
    if (!known) offers.set(text, about === "" ? [] : [about]);
    else if (about !== "" && !known.includes(about)) known.push(about);
  };
  const key = kind.toLowerCase();
  const ranks = (all: readonly Rank[], short: boolean): void => {
    for (const rank of all) {
      if (key === FORMAL_RANK) add(rankText(rank), rank.from);
      else if (key === ABBREVIATION) add(rank.abbreviation, short ? `${rank.name}, ${rank.from}` : rank.name);
      else if (key === ADDRESSED) add(rank.addressedAs ?? (short ? rank.name : null), short ? rank.from : "");
    }
  };
  ranks(own, true);
  for (const text of used) add(text, "");
  ranks(RANKS, false);
  for (const text of EXAMPLES[key] ?? []) add(text, "");
  return Array.from(offers, ([text, about]) => ({ text, about: about.join(", ") }));
}

/** Of what kind a title in front of a name is; null for a word that is none Lexi knows. */
export function titleKind(title: string): string | null {
  const wanted = title.toLowerCase();
  const is = (text: string): boolean => text.toLowerCase() === wanted;
  for (const [kind, all] of Object.entries(EXAMPLES)) {
    const isInFront = kind !== ADDRESSED && !kind.endsWith("suffix") && !/address$|qualifications$/.test(kind);
    if (isInFront && all.some(is)) return kind;
  }
  return RANKS.some((r) => is(r.name)) ? FORMAL_RANK : null;
}

/**
 * What choosing a formal rank fills in: the rank without its abbreviation, that, and how the
 * rank is addressed, if that is known and different. `null` for what it leaves empty.
 */
export function rankNames(typed: string, own: readonly Rank[]): { name: string; abbreviation: string | null; addressedAs: string | null } {
  const text = typed.trim();
  const named = (all: readonly Rank[]): Rank[] => all.filter((r) => rankText(r) === text || r.name === text);
  const found = [named(own), named(RANKS)].find((all) => all.length > 0) ?? [];
  const only = (values: ReadonlyArray<string | null>): string | null => (new Set(values).size === 1 ? (values[0] ?? null) : null);
  const name = found[0]?.name ?? text;
  const addressed = only(found.map((r) => r.addressedAs));
  return { name, abbreviation: only(found.map((r) => r.abbreviation)), addressedAs: addressed === name ? null : addressed };
}

/**
 * The kinds and texts that go with a formal rank in place of `old`, for the names that a
 * character has: what belonged to the old rank goes, and what the user has typed stays.
 */
export function rankChanges(names: readonly NameEntry[], old: string, typed: string, own: readonly Rank[]): NameEntry[] {
  const before = [...own, ...RANKS].filter((r) => r.name === old);
  const { name, abbreviation, addressedAs } = rankNames(typed, own);
  const changes: NameEntry[] = [{ name, kind: FORMAL_RANK }];
  for (const [kind, now, was] of [
    [ABBREVIATION, abbreviation, before.map((r) => r.abbreviation)],
    [ADDRESSED, addressedAs, before.map((r) => r.addressedAs)],
  ] as const) {
    const there = names.find((n) => isCurrent(n) && n.kind?.toLowerCase() === kind)?.name;
    if (there === undefined ? now !== null : was.includes(there)) changes.push({ name: now ?? "", kind });
  }
  return changes;
}
