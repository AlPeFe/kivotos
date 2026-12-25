package me.alpefe.kivotos.data

import android.net.Uri
import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable

@Serializable
data class DiscoveryInfo(
    val service: String = "kivotos",
    @SerialName("vault_id") val vaultId: String = "",
    val name: String = "kivotos",
    val version: String = "",
    val port: Int = 7300,
    @SerialName("auth_required") val authRequired: Boolean = false,
    @SerialName("require_auth_on_lan") val requireAuthOnLan: Boolean = false,
    @SerialName("lan_urls") val lanUrls: List<String> = emptyList(),
    @SerialName("tailscale_url") val tailscaleUrl: String? = null,
    @SerialName("public_url") val publicUrl: String? = null,
)

@Serializable
data class LoginRequest(
    val password: String,
    @SerialName("device_name") val deviceName: String,
)

@Serializable
data class LoginResponse(
    val token: String,
    @SerialName("vault_id") val vaultId: String,
    @SerialName("vault_name") val vaultName: String,
)

@Serializable
data class PlatformDto(
    val id: Long,
    val key: String,
    @SerialName("display_name") val displayName: String,
    val color: String = "#676962",
    @SerialName("game_count") val gameCount: Long = 0,
    @SerialName("mod_count") val modCount: Long = 0,
    @SerialName("is_collection") val isCollection: Boolean = false,
)

@Serializable
data class PlatformSummaryDto(
    val id: Long,
    val key: String,
    @SerialName("display_name") val displayName: String,
    val color: String = "#676962",
)

@Serializable
data class GameSummaryDto(
    val id: Long,
    @SerialName("display_title") val displayTitle: String,
    @SerialName("file_name") val fileName: String,
    @SerialName("platform_key") val platformKey: String = "",
    @SerialName("platform_name") val platformName: String = "",
    @SerialName("cover_url") val coverUrl: String? = null,
)

@Serializable
data class GameMetadataDto(
    @SerialName("game_id") val gameId: Long = 0,
    val title: String? = null,
    val synopsis: String? = null,
    val developer: String? = null,
    val publisher: String? = null,
    val genres: String? = null,
    @SerialName("release_date") val releaseDate: String? = null,
    val rating: Double? = null,
    val players: String? = null,
    @SerialName("cover_url") val coverUrl: String? = null,
    @SerialName("background_url") val backgroundUrl: String? = null,
    @SerialName("logo_url") val logoUrl: String? = null,
)

@Serializable
data class GameDto(
    val id: Long,
    @SerialName("source_id") val sourceId: Long = 0,
    @SerialName("display_title") val displayTitle: String,
    @SerialName("file_name") val fileName: String,
    val extension: String = "",
    @SerialName("size_bytes") val sizeBytes: Long = 0,
    val platform: PlatformSummaryDto,
    @SerialName("last_downloaded_at") val lastDownloadedAt: String? = null,
    @SerialName("item_kind") val itemKind: String = "game",
    @SerialName("mod_type") val modType: String? = null,
    @SerialName("parent_game_id") val parentGameId: Long? = null,
    @SerialName("parent_game") val parentGame: GameSummaryDto? = null,
    @SerialName("mod_count") val modCount: Long = 0,
    val mods: List<GameDto>? = null,
    val metadata: GameMetadataDto? = null,
) {
    val bestTitle: String get() = metadata?.title?.takeIf { it.isNotBlank() } ?: displayTitle
    val isMod: Boolean get() = itemKind == "mod"
}

@Serializable
data class GamesPageDto(
    val items: List<GameDto> = emptyList(),
    val total: Long = 0,
    val page: Long = 1,
    @SerialName("page_size") val pageSize: Long = 50,
)

@Serializable
data class MetadataStatsDto(
    @SerialName("total_games") val totalGames: Long = 0,
    @SerialName("total_mods") val totalMods: Long = 0,
    val scraped: Long = 0,
    @SerialName("with_cover") val withCover: Long = 0,
)

@Serializable
data class VaultProfile(
    val vaultId: String = "",
    val name: String = "kivotos",
    val lanUrl: String = "",
    val tailscaleUrl: String = "",
    val publicUrl: String = "",
    val bearerToken: String = "",
    val basicAuthUser: String = "",
    val basicAuthPass: String = "",
    val authRequired: Boolean = false,
) {
    fun hasAnyEndpoint(): Boolean =
        lanUrl.isNotBlank() || tailscaleUrl.isNotBlank() || publicUrl.isNotBlank()
}

enum class RouteKind(val label: String) {
    LAN("LAN"),
    TAILSCALE("TAILSCALE"),
    PUBLIC("DNS"),
}

data class ActiveEndpoint(
    val kind: RouteKind,
    val baseUrl: String,
    val info: DiscoveryInfo,
)

data class DiscoveredServer(
    val vaultId: String,
    val name: String,
    val host: String,
    val port: Int,
    val authRequired: Boolean,
    val via: String, // "mDNS" or "UDP"
) {
    val url: String get() = "http://$host:$port"
}

enum class ThemeMode(val label: String) {
    AUTO("AUTO"),
    LIGHT("LIGHT"),
    DARK("DARK"),
}

data class DownloadState(
    val gameId: Long,
    val fileName: String,
    val bytesRead: Long,
    val totalBytes: Long,
    val done: Boolean = false,
    val savedLocation: String? = null,
    val error: String? = null,
) {
    val fraction: Float
        get() = if (totalBytes > 0) (bytesRead.toFloat() / totalBytes.toFloat()).coerceIn(0f, 1f) else 0f
}

// ---------------------------------------------------------------------------
// Optional Server -> Mobile ROM Sync models
// ---------------------------------------------------------------------------

@Serializable
data class SyncFolderDto(
    val key: String,
    @SerialName("source_id") val sourceId: Long = 0,
    @SerialName("source_label") val sourceLabel: String = "",
    @SerialName("folder_path") val folderPath: String = "",
    @SerialName("display_name") val displayName: String = "",
    @SerialName("game_count") val gameCount: Long = 0,
    @SerialName("mod_count") val modCount: Long = 0,
    @SerialName("total_bytes") val totalBytes: Long = 0,
    val platforms: List<String> = emptyList(),
)

@Serializable
data class SyncManifestRequest(
    val all: Boolean = false,
    val platforms: List<String> = emptyList(),
    val folders: List<String> = emptyList(),
    @SerialName("game_ids") val gameIds: List<Long> = emptyList(),
    val kind: String = "game",
)

@Serializable
data class SyncManifestItemDto(
    val id: Long,
    @SerialName("source_id") val sourceId: Long = 0,
    @SerialName("folder_path") val folderPath: String = "",
    @SerialName("relative_path") val relativePath: String = "",
    @SerialName("file_name") val fileName: String,
    @SerialName("display_title") val displayTitle: String,
    val extension: String = "",
    @SerialName("size_bytes") val sizeBytes: Long = 0,
    @SerialName("platform_key") val platformKey: String,
    @SerialName("platform_name") val platformName: String = "",
    @SerialName("item_kind") val itemKind: String = "game",
    @SerialName("mod_type") val modType: String? = null,
)

@Serializable
data class SyncManifestDto(
    @SerialName("vault_id") val vaultId: String = "",
    @SerialName("generated_at") val generatedAt: String = "",
    @SerialName("total_items") val totalItems: Int = 0,
    @SerialName("total_bytes") val totalBytes: Long = 0,
    val items: List<SyncManifestItemDto> = emptyList(),
)

@Serializable
enum class SyncScopeMode(val label: String) {
    SELECTED("Selección"),
    ALL("Automático todo"),
}

@Serializable
data class PinnedSyncRom(
    val id: Long,
    val title: String,
    val fileName: String,
    val platformKey: String,
    val sizeBytes: Long = 0,
)

@Serializable
data class SyncConfig(
    val enabled: Boolean = false,
    val scopeMode: SyncScopeMode = SyncScopeMode.SELECTED,
    val autoBackground: Boolean = false,
    val intervalHours: Int = 12,
    val wifiOnly: Boolean = true,
    val lanOnly: Boolean = false,
    val includeMods: Boolean = false,
    val selectedPlatforms: Set<String> = emptySet(),
    val selectedFolders: Set<String> = emptySet(),
    val pinnedRoms: List<PinnedSyncRom> = emptyList(),
    val lastSyncAtMs: Long? = null,
    val lastSyncSummary: String? = null,
) {
    val selectedGameIds: Set<Long>
        get() = pinnedRoms.mapTo(LinkedHashSet()) { it.id }

    fun hasAnySelection(): Boolean =
        scopeMode == SyncScopeMode.ALL ||
            selectedPlatforms.isNotEmpty() ||
            selectedFolders.isNotEmpty() ||
            pinnedRoms.isNotEmpty()
}

data class SyncPlan(
    val totalRemote: Int,
    val alreadyLocal: Int,
    val toDownload: List<SyncManifestItemDto>,
    val bytesToDownload: Long,
)

enum class SyncPhase {
    IDLE,
    PLANNING,
    SYNCING,
    DONE,
    ERROR,
}

data class SyncRunState(
    val phase: SyncPhase = SyncPhase.IDLE,
    val currentFile: String = "",
    val currentPlatform: String = "",
    val completedFiles: Int = 0,
    val totalFiles: Int = 0,
    val skippedFiles: Int = 0,
    val failedFiles: Int = 0,
    val currentBytes: Long = 0L,
    val currentTotalBytes: Long = 0L,
    val totalBytesDone: Long = 0L,
    val totalBytesAll: Long = 0L,
    val message: String? = null,
) {
    val overallFraction: Float
        get() = when {
            totalBytesAll > 0L -> (totalBytesDone.toFloat() / totalBytesAll.toFloat()).coerceIn(0f, 1f)
            totalFiles > 0 -> (completedFiles.toFloat() / totalFiles.toFloat()).coerceIn(0f, 1f)
            else -> 0f
        }
}

/** Parse a `kivotos://connect?id=...&name=...&lan=...&ts=...&public=...&auth=0|1` URI. */
fun parseConnectUri(raw: String, existing: VaultProfile = VaultProfile()): VaultProfile? {
    val trimmed = raw.trim()
    if (!trimmed.startsWith("kivotos://connect")) return null
    val uri = runCatching { Uri.parse(trimmed) }.getOrNull() ?: return null
    val id = uri.getQueryParameter("id")?.trim().orEmpty()
    val name = uri.getQueryParameter("name")?.trim().orEmpty()
    val lan = uri.getQueryParameter("lan")?.trim().orEmpty()
    val ts = uri.getQueryParameter("ts")?.trim().orEmpty()
    val pub = uri.getQueryParameter("public")?.trim().orEmpty()
    val auth = uri.getQueryParameter("auth") == "1"
    return existing.copy(
        vaultId = id.ifBlank { existing.vaultId },
        name = name.ifBlank { existing.name.ifBlank { "kivotos" } },
        lanUrl = lan.ifBlank { existing.lanUrl },
        tailscaleUrl = ts.ifBlank { existing.tailscaleUrl },
        publicUrl = pub.ifBlank { existing.publicUrl },
        authRequired = auth,
    )
}

fun formatBytes(bytes: Long): String {
    if (bytes < 1024L) return "$bytes B"
    val units = arrayOf("KiB", "MiB", "GiB", "TiB")
    var v = bytes.toDouble() / 1024.0
    var idx = 0
    while (v >= 1024.0 && idx < units.lastIndex) {
        v /= 1024.0
        idx++
    }
    return if (v < 10.0) "%.2f %s".format(v, units[idx]) else "%.1f %s".format(v, units[idx])
}

fun platformGlyph(key: String, displayName: String): String = when (key) {
    "pokemon" -> "PK"
    "mods" -> "MOD"
    "nintendo-game-boy" -> "GB"
    "nintendo-game-boy-color" -> "GBC"
    "nintendo-game-boy-advance" -> "GBA"
    "nintendo-nes" -> "NES"
    "nintendo-snes" -> "SNES"
    "nintendo-64" -> "N64"
    "nintendo-ds" -> "NDS"
    "nintendo-3ds" -> "3DS"
    "nintendo-gamecube" -> "GC"
    "nintendo-wii" -> "WII"
    "nintendo-wii-u" -> "WIIU"
    "sony-playstation" -> "PS"
    "sony-playstation-2" -> "PS2"
    "sony-playstation-portable" -> "PSP"
    "sega-genesis" -> "GEN"
    "sega-dreamcast" -> "DC"
    "console-cd" -> "CD"
    "archive-unknown" -> "?"
    else -> displayName.filter { it.isLetterOrDigit() }.take(3).uppercase().ifEmpty { "ROM" }
}
