const PLATFORM_GLYPHS: Record<string, string> = {
  "pokemon": "PK",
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
  "sony-playstation": "PS",
  "sony-playstation-2": "PS2",
  "sony-playstation-portable": "PSP",
  "sega-genesis": "GEN",
  "sega-dreamcast": "DC",
  "console-cd": "CD",
  "archive-unknown": "?",
};

export function platformGlyph(key: string, displayName: string): string {
  return PLATFORM_GLYPHS[key] ?? displayName.replace(/[^A-Za-z0-9]/g, "").slice(0, 3).toUpperCase();
}

export function platformDisplayName(key: string, displayName: string): string {
  if (key === "archive-unknown") return "Sin categoria";
  if (key === "pokemon") return "Pokémon";
  return displayName;
}

export function isCollection(key: string): boolean {
  return key === "pokemon";
}
