export type PillTone = "coral" | "amber" | "lime" | "sky" | "teal" | "violet" | "ink";

const PLATFORM_GLYPHS: Record<string, string> = {
  pokemon: "PKM",
  "nintendo-game-boy": "GB",
  "nintendo-game-boy-color": "GBC",
  "nintendo-game-boy-advance": "GBA",
  "nintendo-nes": "NES",
  "nintendo-snes": "SNES",
  "nintendo-64": "N64",
  "nintendo-ds": "NDS",
  "nintendo-3ds": "3DS",
  "nintendo-gamecube": "GC",
  "nintendo-wii": "WII",
  "nintendo-wii-u": "WIIU",
  "nintendo-switch": "NSW",
  "sony-playstation": "PS1",
  "sony-playstation-2": "PS2",
  "sony-playstation-portable": "PSP",
  "sony-playstation-vita": "VITA",
  "sega-genesis": "GEN",
  "sega-megadrive": "MD",
  "sega-dreamcast": "DC",
  "sega-saturn": "SAT",
  "console-cd": "CD",
  "archive-unknown": "UNK",
};

const PLATFORM_TONES: Record<string, PillTone> = {
  pokemon: "amber",
  "nintendo-game-boy": "lime",
  "nintendo-game-boy-color": "lime",
  "nintendo-game-boy-advance": "violet",
  "nintendo-nes": "coral",
  "nintendo-snes": "violet",
  "nintendo-64": "amber",
  "nintendo-ds": "sky",
  "nintendo-3ds": "coral",
  "nintendo-gamecube": "violet",
  "nintendo-wii": "teal",
  "nintendo-wii-u": "sky",
  "nintendo-switch": "coral",
  "sony-playstation": "sky",
  "sony-playstation-2": "sky",
  "sony-playstation-portable": "teal",
  "sony-playstation-vita": "teal",
  "sega-genesis": "ink",
  "sega-megadrive": "ink",
  "sega-dreamcast": "coral",
  "sega-saturn": "amber",
  "console-cd": "ink",
  "archive-unknown": "ink",
};

export function platformGlyph(key: string, displayName: string): string {
  return (
    PLATFORM_GLYPHS[key] ??
    displayName
      .replace(/[^A-Za-z0-9]/g, "")
      .slice(0, 3)
      .toUpperCase()
  );
}

export function platformPillTone(key: string): PillTone {
  return PLATFORM_TONES[key] ?? "ink";
}

export function platformDisplayName(key: string, displayName: string): string {
  if (key === "archive-unknown") return "Uncategorized";
  if (key === "pokemon") return "Pokémon";
  return displayName;
}

export function isCollection(key: string): boolean {
  return key === "pokemon";
}

export function modTypeTone(modType?: string | null): PillTone {
  switch ((modType ?? "").toLowerCase()) {
    case "patch":
      return "sky";
    case "romhack":
      return "violet";
    case "translation":
      return "teal";
    case "mod":
      return "amber";
    default:
      return "violet";
  }
}

export function modTypeLabel(modType?: string | null): string {
  const t = (modType ?? "").toLowerCase();
  if (!t) return "mod";
  return t;
}
