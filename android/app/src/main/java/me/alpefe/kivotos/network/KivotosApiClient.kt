package me.alpefe.kivotos.network

import android.content.ContentValues
import android.content.Context
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import androidx.documentfile.provider.DocumentFile
import coil.ImageLoader
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json
import me.alpefe.kivotos.data.ActiveEndpoint
import me.alpefe.kivotos.data.DiscoveryInfo
import me.alpefe.kivotos.data.DownloadState
import me.alpefe.kivotos.data.GameDto
import me.alpefe.kivotos.data.GamesPageDto
import me.alpefe.kivotos.data.LoginRequest
import me.alpefe.kivotos.data.LoginResponse
import me.alpefe.kivotos.data.MetadataStatsDto
import me.alpefe.kivotos.data.PlatformDto
import me.alpefe.kivotos.data.RouteKind
import me.alpefe.kivotos.data.SyncFolderDto
import me.alpefe.kivotos.data.SyncManifestDto
import me.alpefe.kivotos.data.SyncManifestRequest
import me.alpefe.kivotos.data.VaultProfile
import okhttp3.Credentials
import okhttp3.HttpUrl.Companion.toHttpUrlOrNull
import okhttp3.MediaType.Companion.toMediaType
import okhttp3.OkHttpClient
import okhttp3.Request
import okhttp3.RequestBody.Companion.toRequestBody
import java.io.IOException
import java.util.concurrent.TimeUnit

class AuthRequiredException : IOException("Authentication required")

class KivotosApiClient(private val context: Context) {

    private val json = Json {
        ignoreUnknownKeys = true
        isLenient = true
    }

    @Volatile
    private var currentProfile: VaultProfile = VaultProfile()

    @Volatile
    private var activeBaseUrl: String = ""

    private val http: OkHttpClient = OkHttpClient.Builder()
        .connectTimeout(5, TimeUnit.SECONDS)
        .readTimeout(25, TimeUnit.SECONDS)
        .addInterceptor { chain ->
            val req = chain.request()
            val builder = req.newBuilder()
            val profile = currentProfile
            if (profile.bearerToken.isNotBlank() && req.header("Authorization") == null) {
                builder.header("Authorization", "Bearer ${profile.bearerToken}")
            } else if (profile.basicAuthUser.isNotBlank() && req.header("Authorization") == null) {
                builder.header(
                    "Authorization",
                    Credentials.basic(profile.basicAuthUser, profile.basicAuthPass),
                )
            }
            chain.proceed(builder.build())
        }
        .build()

    val imageLoader: ImageLoader = ImageLoader.Builder(context)
        .okHttpClient(http)
        .crossfade(true)
        .build()

    fun configure(profile: VaultProfile, baseUrl: String) {
        currentProfile = profile
        activeBaseUrl = normalizeBaseUrl(baseUrl)
    }

    fun mediaUrl(pathOrUrl: String?): String? {
        if (pathOrUrl.isNullOrBlank()) return null
        if (pathOrUrl.startsWith("http://") || pathOrUrl.startsWith("https://")) return pathOrUrl
        if (activeBaseUrl.isBlank()) return null
        val suffix = if (pathOrUrl.startsWith("/")) pathOrUrl else "/$pathOrUrl"
        return "$activeBaseUrl$suffix"
    }

    /**
     * Multi-endpoint auto-switching: probes LAN -> Tailscale -> Public DNS in priority order
     * and returns the fastest reachable route matching `profile.vaultId` (if set).
     */
    suspend fun resolveBestEndpoint(profile: VaultProfile): ActiveEndpoint? = withContext(Dispatchers.IO) {
        currentProfile = profile
        val candidates = buildList {
            if (profile.lanUrl.isNotBlank()) add(RouteKind.LAN to normalizeBaseUrl(profile.lanUrl))
            if (profile.tailscaleUrl.isNotBlank()) add(RouteKind.TAILSCALE to normalizeBaseUrl(profile.tailscaleUrl))
            if (profile.publicUrl.isNotBlank()) add(RouteKind.PUBLIC to normalizeBaseUrl(profile.publicUrl))
        }

        for ((kind, url) in candidates) {
            val timeoutMs = when (kind) {
                RouteKind.LAN -> 900L
                RouteKind.TAILSCALE -> 2200L
                RouteKind.PUBLIC -> 3500L
            }
            val info = probeDiscoveryInfo(url, profile, timeoutMs)
            if (info != null) {
                if (profile.vaultId.isNotBlank() && info.vaultId.isNotBlank() && info.vaultId != profile.vaultId) {
                    continue
                }
                activeBaseUrl = url
                return@withContext ActiveEndpoint(kind, url, info)
            }
        }
        null
    }

    private fun probeDiscoveryInfo(baseUrl: String, profile: VaultProfile, timeoutMs: Long): DiscoveryInfo? {
        val probeClient = http.newBuilder()
            .connectTimeout(timeoutMs, TimeUnit.MILLISECONDS)
            .readTimeout(timeoutMs, TimeUnit.MILLISECONDS)
            .build()
        val reqBuilder = Request.Builder().url("$baseUrl/api/discovery/info").get()
        if (profile.basicAuthUser.isNotBlank()) {
            reqBuilder.header("Authorization", Credentials.basic(profile.basicAuthUser, profile.basicAuthPass))
        }
        return runCatching {
            probeClient.newCall(reqBuilder.build()).execute().use { resp ->
                if (!resp.isSuccessful) return null
                val body = resp.body?.string() ?: return null
                json.decodeFromString<DiscoveryInfo>(body)
            }
        }.getOrNull()
    }

    suspend fun login(baseUrl: String, password: String): LoginResponse = withContext(Dispatchers.IO) {
        val url = "${normalizeBaseUrl(baseUrl)}/api/auth/login"
        val deviceName = "${Build.MANUFACTURER} ${Build.MODEL}".trim().ifBlank { "Android" }
        val payload = json.encodeToString(LoginRequest(password = password, deviceName = deviceName))
        val reqBuilder = Request.Builder()
            .url(url)
            .post(payload.toRequestBody("application/json".toMediaType()))
        if (currentProfile.basicAuthUser.isNotBlank()) {
            reqBuilder.header(
                "Authorization",
                Credentials.basic(currentProfile.basicAuthUser, currentProfile.basicAuthPass),
            )
        }
        http.newCall(reqBuilder.build()).execute().use { resp ->
            val body = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) {
                throw IOException("Login failed (${resp.code}): $body")
            }
            json.decodeFromString<LoginResponse>(body)
        }
    }

    suspend fun platforms(): List<PlatformDto> = getJson("/api/platforms")

    suspend fun metadataStats(): MetadataStatsDto = getJson("/api/metadata/stats")

    suspend fun games(
        platform: String? = null,
        kind: String = "game",
        q: String? = null,
        pageSize: Int = 200,
    ): GamesPageDto {
        val urlBuilder = "$activeBaseUrl/api/games".toHttpUrlOrNull()?.newBuilder()
            ?: throw IOException("No active server")
        if (!platform.isNullOrBlank()) urlBuilder.addQueryParameter("platform", platform)
        urlBuilder.addQueryParameter("kind", kind)
        if (!q.isNullOrBlank()) urlBuilder.addQueryParameter("q", q)
        urlBuilder.addQueryParameter("pageSize", pageSize.toString())
        return getJsonUrl(urlBuilder.build().toString())
    }

    suspend fun mods(platform: String? = null, q: String? = null, pageSize: Int = 200): GamesPageDto {
        val urlBuilder = "$activeBaseUrl/api/mods".toHttpUrlOrNull()?.newBuilder()
            ?: throw IOException("No active server")
        if (!platform.isNullOrBlank()) urlBuilder.addQueryParameter("platform", platform)
        if (!q.isNullOrBlank()) urlBuilder.addQueryParameter("q", q)
        urlBuilder.addQueryParameter("pageSize", pageSize.toString())
        return getJsonUrl(urlBuilder.build().toString())
    }

    suspend fun gameDetail(id: Long): GameDto = getJson("/api/games/$id")

    suspend fun syncFolders(): List<SyncFolderDto> = getJson("/api/sync/folders")

    suspend fun syncManifest(request: SyncManifestRequest): SyncManifestDto = withContext(Dispatchers.IO) {
        if (activeBaseUrl.isBlank()) throw IOException("No active server")
        val payload = json.encodeToString(request)
        val req = Request.Builder()
            .url("$activeBaseUrl/api/sync/manifest")
            .post(payload.toRequestBody("application/json".toMediaType()))
            .build()
        http.newCall(req).execute().use { resp ->
            if (resp.code == 401) throw AuthRequiredException()
            val body = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) throw IOException("HTTP ${resp.code}: $body")
            json.decodeFromString<SyncManifestDto>(body)
        }
    }

    /**
     * Open a streaming HTTP response for a ROM, optionally requesting a byte range
     * (`Range: bytes=<resumeFrom>-`) for resumable sync transfers.
     */
    fun openRomDownloadResponse(romId: Long, resumeFrom: Long = 0L): okhttp3.Response {
        if (activeBaseUrl.isBlank()) throw IOException("No active server")
        val reqBuilder = Request.Builder()
            .url("$activeBaseUrl/api/roms/$romId/download")
            .get()
        if (resumeFrom > 0L) {
            reqBuilder.header("Range", "bytes=$resumeFrom-")
        }
        val downloadClient = http.newBuilder()
            .readTimeout(120, TimeUnit.SECONDS)
            .build()
        val resp = downloadClient.newCall(reqBuilder.build()).execute()
        if (resp.code == 401) {
            resp.close()
            throw AuthRequiredException()
        }
        if (!resp.isSuccessful && resp.code != 206) {
            val code = resp.code
            resp.close()
            throw IOException("HTTP $code")
        }
        return resp
    }

    /**
     * Stream a ROM or mod directly into the user's configured SAF emulator folder (if set)
     * or `Downloads/kivotos/<platform>/` via MediaStore.
     */
    suspend fun downloadGame(
        game: GameDto,
        safTreeUri: String?,
        onProgress: (DownloadState) -> Unit,
    ): DownloadState = withContext(Dispatchers.IO) {
        val downloadUrl = "$activeBaseUrl/api/roms/${game.id}/download"
        val req = Request.Builder().url(downloadUrl).get().build()

        val downloadClient = http.newBuilder()
            .readTimeout(120, TimeUnit.SECONDS)
            .build()

        try {
            downloadClient.newCall(req).execute().use { resp ->
                if (resp.code == 401) throw AuthRequiredException()
                if (!resp.isSuccessful) throw IOException("HTTP ${resp.code}")

                val total = resp.body?.contentLength()?.takeIf { it > 0 } ?: game.sizeBytes
                val input = resp.body?.byteStream() ?: throw IOException("Empty body")

                val (outStream, savedLabel) = openDestinationStream(game, safTreeUri)
                outStream.use { out ->
                    val buf = ByteArray(64 * 1024)
                    var readTotal = 0L
                    var lastEmit = 0L
                    while (true) {
                        val n = input.read(buf)
                        if (n <= 0) break
                        out.write(buf, 0, n)
                        readTotal += n
                        val now = System.currentTimeMillis()
                        if (now - lastEmit > 120L) {
                            lastEmit = now
                            onProgress(
                                DownloadState(
                                    gameId = game.id,
                                    fileName = game.fileName,
                                    bytesRead = readTotal,
                                    totalBytes = total,
                                ),
                            )
                        }
                    }
                    out.flush()
                    val finished = DownloadState(
                        gameId = game.id,
                        fileName = game.fileName,
                        bytesRead = readTotal,
                        totalBytes = total.coerceAtLeast(readTotal),
                        done = true,
                        savedLocation = savedLabel,
                    )
                    onProgress(finished)
                    finished
                }
            }
        } catch (e: Exception) {
            val failed = DownloadState(
                gameId = game.id,
                fileName = game.fileName,
                bytesRead = 0,
                totalBytes = game.sizeBytes,
                error = e.message ?: "Download failed",
            )
            onProgress(failed)
            failed
        }
    }

    private fun openDestinationStream(
        game: GameDto,
        safTreeUri: String?,
    ): Pair<java.io.OutputStream, String> {
        // 1. Prefer user's SAF emulator folder for this platform.
        if (!safTreeUri.isNullOrBlank()) {
            val tree = DocumentFile.fromTreeUri(context, Uri.parse(safTreeUri))
            if (tree != null && tree.canWrite()) {
                tree.findFile(game.fileName)?.delete()
                val doc = tree.createFile("application/octet-stream", game.fileName)
                if (doc != null) {
                    val os = context.contentResolver.openOutputStream(doc.uri)
                    if (os != null) {
                        return os to "Emulator folder / ${game.fileName}"
                    }
                }
            }
        }

        // 2. Fallback: Downloads/kivotos/<platform>/ via MediaStore (API 29+) or external dir.
        val subPath = "kivotos/${game.platform.key}"
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            val values = ContentValues().apply {
                put(MediaStore.Downloads.DISPLAY_NAME, game.fileName)
                put(MediaStore.Downloads.MIME_TYPE, "application/octet-stream")
                put(MediaStore.Downloads.RELATIVE_PATH, "${Environment.DIRECTORY_DOWNLOADS}/$subPath")
            }
            val uri = context.contentResolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
                ?: throw IOException("Failed to create download entry")
            val os = context.contentResolver.openOutputStream(uri)
                ?: throw IOException("Failed to open output stream")
            return os to "Downloads/$subPath/${game.fileName}"
        } else {
            val dir = java.io.File(
                context.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS),
                subPath,
            )
            dir.mkdirs()
            val file = java.io.File(dir, game.fileName)
            return file.outputStream() to file.absolutePath
        }
    }

    private suspend inline fun <reified T> getJson(path: String): T {
        if (activeBaseUrl.isBlank()) throw IOException("No active server")
        return getJsonUrl("$activeBaseUrl$path")
    }

    private suspend inline fun <reified T> getJsonUrl(url: String): T = withContext(Dispatchers.IO) {
        val req = Request.Builder().url(url).get().build()
        http.newCall(req).execute().use { resp ->
            if (resp.code == 401) throw AuthRequiredException()
            val body = resp.body?.string().orEmpty()
            if (!resp.isSuccessful) throw IOException("HTTP ${resp.code}: $body")
            json.decodeFromString<T>(body)
        }
    }

    companion object {
        fun normalizeBaseUrl(raw: String): String {
            var s = raw.trim().trimEnd('/')
            if (s.isNotEmpty() && !s.startsWith("http://") && !s.startsWith("https://")) {
                s = "http://$s"
            }
            return s
        }
    }
}
