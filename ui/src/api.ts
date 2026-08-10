// Typed API client for the kivotos backend.

export interface Platform {
  id: number;
  key: string;
  display_name: string;
  color: string;
  game_count: number;
  /** True for virtual shelves (e.g. Pokémon) that aggregate across sources. */
  is_collection?: boolean;
}

export interface PlatformSummary {
  id: number;
  key: string;
  display_name: string;
  color: string;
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

export interface Settings {
  screenscraper_devid: string | null;
  screenscraper_devpassword: string | null;
  screenscraper_ssid: string | null;
  screenscraper_sspassword: string | null;
  screenscraper_region: string;
  screenscraper_langue: string;
  steamgriddb_api_key: string | null;
  admin_token_set: boolean;
  admin_token: string | null;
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
  games: (params: {
    platform?: string;
    q?: string;
    page?: number;
    pageSize?: number;
  }) => {
    const u = new URL("/api/games", window.location.origin);
    if (params.platform) u.searchParams.set("platform", params.platform);
    if (params.q) u.searchParams.set("q", params.q);
    if (params.page) u.searchParams.set("page", String(params.page));
    if (params.pageSize) u.searchParams.set("pageSize", String(params.pageSize));
    return getJson<GamesPage>(u.pathname + u.search);
  },
  game: (id: number) => getJson<Game>(`/api/games/${id}`),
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
  },

  settings: {
    get: () => getJson<Settings>("/api/settings"),
    update: (values: Record<string, string>) =>
      putJson<Settings>("/api/settings", values),
    test: (provider?: string) =>
      postJson<TestResult[]>("/api/settings/test", { provider }),
  },

  scrape: {
    game: (id: number) =>
      postJson<ScrapeResult>(`/api/games/${id}/scrape`),
    all: (limit?: number) =>
      postJson<{ attempted: number; scraped: number; failed: number; results: ScrapeResult[] }>(
        "/api/scrape-all",
        { limit },
      ),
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
  if (min < 60) return `${min} min ago`;
  const hr = Math.floor(min / 60);
  if (hr < 24) return `${hr} h ago`;
  const day = Math.floor(hr / 24);
  if (day < 30) return `${day} d ago`;
  const mon = Math.floor(day / 30);
  if (mon < 12) return `${mon} mo ago`;
  return `${Math.floor(mon / 12)} y ago`;
}
