// Typed API client for the kivotos backend.

export type ItemKind = "game" | "mod";

export interface Platform {
  id: number;
  key: string;
  display_name: string;
  color: string;
  game_count: number;
  mod_count?: number;
  /** True for virtual shelves (e.g. Pokémon) that aggregate across sources. */
  is_collection?: boolean;
}

export interface PlatformSummary {
  id: number;
  key: string;
  display_name: string;
  color: string;
}

export interface GameSummary {
  id: number;
  display_title: string;
  file_name: string;
  platform_key: string;
  platform_name: string;
  cover_url?: string | null;
}

export interface Game {
  id: number;
  source_id: number;
  display_title: string;
  file_name: string;
  extension: string;
  size_bytes: number;
  platform: PlatformSummary;
  last_downloaded_at: string | null;
  item_kind?: ItemKind;
  mod_type?: string | null; // "patch" | "romhack" | "translation" | "mod"
  parent_game_id?: number | null;
  parent_game?: GameSummary | null;
  mod_count?: number;
  mods?: Game[];
  metadata?: GameMetadata | null;
}

export interface GameMetadata {
  game_id: number;
  screenscraper_id: number | null;
  sgdb_id: number | null;
  title: string | null;
  synopsis: string | null;
  developer: string | null;
  publisher: string | null;
  genres: string | null;
  release_date: string | null;
  rating: number | null;
  players: string | null;
  cover_url: string | null;
  background_url: string | null;
  logo_url: string | null;
  scraped_at: string;
}

export interface MetadataStats {
  total_games: number;
  total_mods: number;
  scraped: number;
  with_cover: number;
}

export interface Settings {
  screenscraper_devid: string | null;
  screenscraper_devpassword: string | null;
  screenscraper_ssid: string | null;
  screenscraper_sspassword: string | null;
  screenscraper_region: string;
  screenscraper_langue: string;
  steamgriddb_api_key: string | null;
  artwork_preference: "screenscraper" | "steamgriddb";
  auto_scrape_on_scan: boolean;
  md5_hash_limit_mb: number;
  mods_auto_detect: boolean;
  mods_auto_link: boolean;
  mods_folder_keywords: string;
  show_pokemon_collection: boolean;
  default_view_mode: "grid" | "list";
  vault_id: string;
  vault_name: string;
  tailscale_url: string | null;
  public_url: string | null;
  access_password_set: boolean;
  require_auth_on_lan: boolean;
  admin_token_set: boolean;
  admin_token_from_env: boolean;
  admin_token: string | null;
}

export interface DiscoveryQr {
  connect_uri: string;
  svg: string;
}

export interface AccessTokenInfo {
  id: number;
  name: string;
  created_at: string;
  last_used_at: string | null;
}

export interface SystemInfo {
  port: number;
  data_dir: string;
  db_path: string;
  media_dir: string;
  log_level: string;
  mcp_endpoint: string;
  admin_token_from_env: boolean;
  sources_count: number;
  games_count: number;
  mods_count: number;
  scraped_count: number;
  with_cover_count: number;
}

export interface TestResult {
  provider: string;
  ok: boolean;
  message: string;
}

export interface ScrapeResult {
  game_id: number;
  title: string | null;
  scraped: boolean;
  message: string;
  metadata: GameMetadata | null;
}

export interface ScrapeAllResult {
  attempted: number;
  scraped: number;
  failed: number;
  results: ScrapeResult[];
}

export interface GamesPage {
  items: Game[];
  total: number;
  page: number;
  page_size: number;
}

export interface Source {
  id: number;
  kind: string;
  path: string;
  label: string | null;
  added_at: string;
  last_scan_at: string | null;
}

export interface Session {
  is_admin: boolean;
}

export interface ScanReport {
  source_id?: number;
  path?: string;
  discovered: number;
  upserted: number;
  removed: number;
}

const base = "";

const ADMIN_TOKEN_KEY = "kivotos.admin-token";

export function getAdminToken(): string | null {
  return window.localStorage.getItem(ADMIN_TOKEN_KEY);
}

export function setAdminToken(token: string | null) {
  if (token) window.localStorage.setItem(ADMIN_TOKEN_KEY, token);
  else window.localStorage.removeItem(ADMIN_TOKEN_KEY);
}

function authHeaders(): Record<string, string> {
  const t = getAdminToken();
  return t ? { "X-Admin-Token": t } : {};
}

async function getJson<T>(path: string): Promise<T> {
  const res = await fetch(base + path, { headers: authHeaders() });
  if (!res.ok) throw new Error(`${res.status} ${await res.text()}`);
  return res.json();
}

async function postJson<T>(path: string, body?: unknown): Promise<T> {
  const res = await fetch(base + path, {
    method: "POST",
    headers: { "Content-Type": "application/json", ...authHeaders() },
    body: body !== undefined ? JSON.stringify(body) : undefined,
  });
  if (!res.ok) throw new Error(`${res.status} ${await res.text()}`);
  return res.json();
}

async function patchJson<T>(path: string, body: unknown): Promise<T> {
  const res = await fetch(base + path, {
    method: "PATCH",
    headers: { "Content-Type": "application/json", ...authHeaders() },
    body: JSON.stringify(body),
  });
  if (!res.ok) throw new Error(`${res.status} ${await res.text()}`);
  return res.json();
}

async function putJson<T>(path: string, body: unknown): Promise<T> {
  const res = await fetch(base + path, {
    method: "PUT",
    headers: { "Content-Type": "application/json", ...authHeaders() },
    body: JSON.stringify(body),
  });
  if (!res.ok) throw new Error(`${res.status} ${await res.text()}`);
  return res.json();
}

async function deleteJson<T>(path: string): Promise<T> {
  const res = await fetch(base + path, {
    method: "DELETE",
    headers: authHeaders(),
  });
  if (!res.ok) throw new Error(`${res.status} ${await res.text()}`);
  return res.json();
}

export const api = {
  session: () => getJson<Session>("/api/session"),
  platforms: () => getJson<Platform[]>("/api/platforms"),
  metadataStats: () => getJson<MetadataStats>("/api/metadata/stats"),

  games: (params: {
    platform?: string;
    kind?: ItemKind | "all";
    parent_game_id?: number;
    q?: string;
    page?: number;
    pageSize?: number;
  }) => {
    const u = new URL("/api/games", window.location.origin);
    if (params.platform) u.searchParams.set("platform", params.platform);
    if (params.kind) u.searchParams.set("kind", params.kind);
    if (params.parent_game_id !== undefined) {
      u.searchParams.set("parent_game_id", String(params.parent_game_id));
    }
    if (params.q) u.searchParams.set("q", params.q);
    if (params.page) u.searchParams.set("page", String(params.page));
    if (params.pageSize) u.searchParams.set("pageSize", String(params.pageSize));
    return getJson<GamesPage>(u.pathname + u.search);
  },

  mods: (params: {
    platform?: string;
    q?: string;
    parent_game_id?: number;
    page?: number;
    pageSize?: number;
  } = {}) => {
    const u = new URL("/api/mods", window.location.origin);
    if (params.platform) u.searchParams.set("platform", params.platform);
    if (params.q) u.searchParams.set("q", params.q);
    if (params.parent_game_id !== undefined) {
      u.searchParams.set("parent_game_id", String(params.parent_game_id));
    }
    if (params.page) u.searchParams.set("page", String(params.page));
    if (params.pageSize) u.searchParams.set("pageSize", String(params.pageSize));
    return getJson<GamesPage>(u.pathname + u.search);
  },

  game: (id: number) => getJson<Game>(`/api/games/${id}`),
  gameMods: (id: number) => getJson<Game[]>(`/api/games/${id}/mods`),
  downloadUrl: (id: number) => `/api/roms/${id}/download`,

  sources: {
    list: () => getJson<Source[]>("/api/sources"),
    add: (body: { path: string; kind?: string; label?: string }) =>
      postJson<Source>("/api/sources", body),
    remove: (id: number) => deleteJson<{ deleted: number }>(`/api/sources/${id}`),
    scan: (id: number) => postJson<ScanReport>(`/api/sources/${id}/scan`),
    scanAll: () => postJson<{ scans: ScanReport[] }>("/api/sources/scan-all"),
  },

  games_admin: {
    setPlatform: (id: number, platform_id: number | null) =>
      patchJson<{ game_id: number; platform_override: number | null }>(
        `/api/games/${id}/platform`,
        { platform_id },
      ),
    setClassification: (
      id: number,
      body: {
        item_kind?: ItemKind | null;
        parent_game_id?: number | null;
        clear_parent?: boolean;
      },
    ) => patchJson<Game>(`/api/games/${id}/classification`, body),
  },

  settings: {
    get: () => getJson<Settings>("/api/settings"),
    update: (values: Record<string, string | boolean | number | null>) =>
      putJson<Settings>("/api/settings", values),
    test: (provider?: string) =>
      postJson<TestResult[]>("/api/settings/test", { provider }),
    systemInfo: () => getJson<SystemInfo>("/api/system/info"),
    discoveryQr: () => getJson<DiscoveryQr>("/api/discovery/qr"),
    accessTokens: () => getJson<AccessTokenInfo[]>("/api/auth/tokens"),
    revokeToken: (id: number) => deleteJson<{ revoked: boolean; id: number }>(`/api/auth/tokens/${id}`),
    relinkMods: () => postJson<{ linked: number }>("/api/mods/relink"),
    clearMetadataCache: () => deleteJson<{ cleared: number }>("/api/metadata/cache"),
  },

  scrape: {
    game: (id: number, opts?: { query?: string; force?: boolean }) =>
      postJson<ScrapeResult>(`/api/games/${id}/scrape`, opts ?? {}),
    all: (opts?: { limit?: number; force?: boolean; platform?: string }) =>
      postJson<ScrapeAllResult>("/api/scrape-all", opts ?? {}),
  },
};

export function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KiB", "MiB", "GiB", "TiB"];
  let v = bytes / 1024;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i++;
  }
  return `${v.toFixed(v < 10 ? 2 : 1)} ${units[i]}`;
}

export function relativeTime(iso: string | null): string {
  if (!iso) return "Never";
  const t = new Date(iso).getTime();
  const now = Date.now();
  const diff = Math.max(0, now - t);
  const sec = Math.floor(diff / 1000);
  if (sec < 60) return "Just now";
  const min = Math.floor(sec / 60);
  if (min < 60) return `${min}m ago`;
  const hr = Math.floor(min / 60);
  if (hr < 24) return `${hr}h ago`;
  const day = Math.floor(hr / 24);
  if (day < 30) return `${day}d ago`;
  const mon = Math.floor(day / 30);
  if (mon < 12) return `${mon}mo ago`;
  return `${Math.floor(mon / 12)}y ago`;
}
