package me.alpefe.kivotos.sync

import android.content.ContentUris
import android.content.ContentValues
import android.content.Context
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.DocumentsContract
import android.provider.MediaStore
import androidx.documentfile.provider.DocumentFile
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.withContext
import me.alpefe.kivotos.data.GameDto
import me.alpefe.kivotos.data.SyncConfig
import me.alpefe.kivotos.data.SyncManifestItemDto
import me.alpefe.kivotos.data.SyncManifestRequest
import me.alpefe.kivotos.data.SyncPhase
import me.alpefe.kivotos.data.SyncPlan
import me.alpefe.kivotos.data.SyncRunState
import me.alpefe.kivotos.data.SyncScopeMode
import me.alpefe.kivotos.data.VaultStore
import me.alpefe.kivotos.data.formatBytes
import me.alpefe.kivotos.network.KivotosApiClient
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import kotlin.coroutines.coroutineContext

/**
 * Optional Server -> Mobile ROM synchronization engine.
 *
 * Non-destructive by design: never deletes local ROMs or modifies the server.
 * Compares server manifest items against local SAF / MediaStore files by
 * `(fileName, sizeBytes)` and downloads only missing or mismatched ROMs with
 * HTTP Range resume support.
 */
class RomSyncEngine(
    private val context: Context,
    private val store: VaultStore,
    private val api: KivotosApiClient,
) {

    private sealed interface DestTarget {
        data class Saf(val treeUri: Uri, val parentDocId: String, val dirDoc: DocumentFile) : DestTarget
        data class MediaStoreDir(val relativePath: String) : DestTarget
        data class LegacyDir(val dir: File) : DestTarget
    }

    /** Build a sync plan from the persisted [SyncConfig] without downloading anything. */
    suspend fun planFromConfig(config: SyncConfig): SyncPlan = withContext(Dispatchers.IO) {
        if (!config.hasAnySelection()) {
            return@withContext SyncPlan(0, 0, emptyList(), 0L)
        }
        val kind = if (config.includeMods) "all" else "game"
        val req = if (config.scopeMode == SyncScopeMode.ALL) {
            SyncManifestRequest(all = true, kind = kind)
        } else {
            SyncManifestRequest(
                all = false,
                platforms = config.selectedPlatforms.toList(),
                folders = config.selectedFolders.toList(),
                gameIds = config.selectedGameIds.toList(),
                kind = kind,
            )
        }
        val manifest = api.syncManifest(req)
        diffAgainstLocal(manifest.items)
    }

    /** Build a sync plan for a manually selected list of [GameDto]s. */
    suspend fun planForGames(games: List<GameDto>): SyncPlan = withContext(Dispatchers.IO) {
        val items = games.map { g ->
            SyncManifestItemDto(
                id = g.id,
                sourceId = g.sourceId,
                fileName = g.fileName,
                displayTitle = g.bestTitle,
                extension = g.extension,
                sizeBytes = g.sizeBytes,
                platformKey = g.platform.key,
                platformName = g.platform.displayName,
                itemKind = g.itemKind,
                modType = g.modType,
            )
        }
        diffAgainstLocal(items)
    }

    /** Execute a full sync based on [config], streaming progress via [onState]. */
    suspend fun syncConfig(
        config: SyncConfig,
        onState: (SyncRunState) -> Unit = {},
    ): SyncRunState {
        onState(SyncRunState(phase = SyncPhase.PLANNING, message = "Comparando con el servidor…"))
        val plan = try {
            planFromConfig(config)
        } catch (ce: CancellationException) {
            throw ce
        } catch (e: Exception) {
            val err = SyncRunState(phase = SyncPhase.ERROR, message = e.message ?: "Error al consultar el manifiesto")
            onState(err)
            return err
        }
        val result = executePlan(plan, onState)
        persistSummary(result)
        return result
    }

    /** Execute a manual sync for a user-picked subset of ROMs. */
    suspend fun syncGames(
        games: List<GameDto>,
        onState: (SyncRunState) -> Unit = {},
    ): SyncRunState {
        onState(SyncRunState(phase = SyncPhase.PLANNING, message = "Comprobando ${games.size} ROM(s) locales…"))
        val plan = try {
            planForGames(games)
        } catch (ce: CancellationException) {
            throw ce
        } catch (e: Exception) {
            val err = SyncRunState(phase = SyncPhase.ERROR, message = e.message ?: "Error al comprobar archivos locales")
            onState(err)
            return err
        }
        val result = executePlan(plan, onState)
        persistSummary(result)
        return result
    }

    /** Execute a precomputed [SyncPlan]. */
    suspend fun executePlan(
        plan: SyncPlan,
        onState: (SyncRunState) -> Unit = {},
    ): SyncRunState = withContext(Dispatchers.IO) {
        if (plan.toDownload.isEmpty()) {
            val msg = if (plan.totalRemote == 0) {
                "No hay ROMs seleccionadas para sincronizar."
            } else {
                "Todo al día (${plan.alreadyLocal} ROMs ya en el dispositivo)."
            }
            val done = SyncRunState(
                phase = SyncPhase.DONE,
                completedFiles = 0,
                totalFiles = 0,
                skippedFiles = plan.alreadyLocal,
                message = msg,
            )
            onState(done)
            return@withContext done
        }

        val totalFiles = plan.toDownload.size
        val totalBytesAll = plan.bytesToDownload
        var completedFiles = 0
        var failedFiles = 0
        var bytesDoneCompleted = 0L
        var lastError: String? = null

        val targetCache = HashMap<String, DestTarget>()

        for (item in plan.toDownload) {
            coroutineContext.ensureActive()
            val target = targetCache.getOrPut(item.platformKey) {
                resolveDestTarget(item.platformKey, createIfMissing = true)
            }

            onState(
                SyncRunState(
                    phase = SyncPhase.SYNCING,
                    currentFile = item.fileName,
                    currentPlatform = item.platformName.ifBlank { item.platformKey },
                    completedFiles = completedFiles,
                    totalFiles = totalFiles,
                    skippedFiles = plan.alreadyLocal,
                    failedFiles = failedFiles,
                    currentBytes = 0L,
                    currentTotalBytes = item.sizeBytes,
                    totalBytesDone = bytesDoneCompleted,
                    totalBytesAll = totalBytesAll,
                ),
            )

            try {
                downloadItem(item, target) { fileBytesRead, fileTotal ->
                    onState(
                        SyncRunState(
                            phase = SyncPhase.SYNCING,
                            currentFile = item.fileName,
                            currentPlatform = item.platformName.ifBlank { item.platformKey },
                            completedFiles = completedFiles,
                            totalFiles = totalFiles,
                            skippedFiles = plan.alreadyLocal,
                            failedFiles = failedFiles,
                            currentBytes = fileBytesRead,
                            currentTotalBytes = fileTotal,
                            totalBytesDone = (bytesDoneCompleted + fileBytesRead).coerceAtMost(totalBytesAll.coerceAtLeast(bytesDoneCompleted + fileBytesRead)),
                            totalBytesAll = totalBytesAll,
                        ),
                    )
                }
                completedFiles++
                bytesDoneCompleted += item.sizeBytes.coerceAtLeast(0L)
            } catch (ce: CancellationException) {
                throw ce
            } catch (e: Exception) {
                failedFiles++
                lastError = "${item.fileName}: ${e.message ?: "error"}"
            }
        }

        val summary = buildString {
            append("$completedFiles descargada(s)")
            if (plan.alreadyLocal > 0) append(" · ${plan.alreadyLocal} ya presentes")
            if (failedFiles > 0) append(" · $failedFiles con error")
            if (completedFiles > 0) append(" (${formatBytes(bytesDoneCompleted)})")
            if (lastError != null && completedFiles == 0) append(" — $lastError")
        }

        val finalState = SyncRunState(
            phase = if (failedFiles > 0 && completedFiles == 0) SyncPhase.ERROR else SyncPhase.DONE,
            completedFiles = completedFiles,
            totalFiles = totalFiles,
            skippedFiles = plan.alreadyLocal,
            failedFiles = failedFiles,
            totalBytesDone = bytesDoneCompleted,
            totalBytesAll = totalBytesAll,
            message = summary,
        )
        onState(finalState)
        finalState
    }

    private fun persistSummary(state: SyncRunState) {
        val current = store.loadSyncConfig()
        val updated = current.copy(
            lastSyncAtMs = System.currentTimeMillis(),
            lastSyncSummary = state.message,
        )
        store.saveSyncConfig(updated)
    }

    private fun diffAgainstLocal(items: List<SyncManifestItemDto>): SyncPlan {
        if (items.isEmpty()) return SyncPlan(0, 0, emptyList(), 0L)

        // Scan each platform folder once.
        val localByPlatform = HashMap<String, Map<String, Long>>()
        for (platformKey in items.map { it.platformKey }.distinct()) {
            val target = resolveDestTarget(platformKey, createIfMissing = false)
            localByPlatform[platformKey] = scanLocalFiles(target)
        }

        var alreadyLocal = 0
        val toDownload = ArrayList<SyncManifestItemDto>()
        var bytesToDownload = 0L

        for (item in items) {
            val localMap = localByPlatform[item.platformKey].orEmpty()
            val localSize = localMap[item.fileName]
            val matches = localSize != null && (item.sizeBytes <= 0L || localSize == item.sizeBytes)
            if (matches) {
                alreadyLocal++
            } else {
                toDownload.add(item)
                bytesToDownload += item.sizeBytes.coerceAtLeast(0L)
            }
        }

        return SyncPlan(
            totalRemote = items.size,
            alreadyLocal = alreadyLocal,
            toDownload = toDownload,
            bytesToDownload = bytesToDownload,
        )
    }

    /**
     * Resolve destination folder for [platformKey]:
     * 1. Platform's configured SAF emulator folder (highest priority).
     * 2. Optional global Sync Root SAF folder (`<root>/<platformKey>/`).
     * 3. Fallback `Downloads/kivotos/<platformKey>/` via MediaStore (API 29+) or app external dir.
     */
    private fun resolveDestTarget(platformKey: String, createIfMissing: Boolean): DestTarget {
        // 1. Per-platform SAF folder
        val platformSaf = store.getPlatformFolderUri(platformKey)
        if (!platformSaf.isNullOrBlank()) {
            val treeUri = Uri.parse(platformSaf)
            val tree = DocumentFile.fromTreeUri(context, treeUri)
            if (tree != null && tree.canWrite()) {
                val docId = DocumentsContract.getTreeDocumentId(treeUri)
                return DestTarget.Saf(treeUri, docId, tree)
            }
        }

        // 2. Global sync root SAF folder -> subfolder <platformKey>
        val rootSaf = store.getSyncRootFolderUri()
        if (!rootSaf.isNullOrBlank()) {
            val rootUri = Uri.parse(rootSaf)
            val rootTree = DocumentFile.fromTreeUri(context, rootUri)
            if (rootTree != null && rootTree.canWrite()) {
                val existingSub = rootTree.findFile(platformKey)?.takeIf { it.isDirectory }
                val sub = existingSub ?: if (createIfMissing) rootTree.createDirectory(platformKey) else null
                if (sub != null) {
                    val subDocId = DocumentsContract.getDocumentId(sub.uri)
                    return DestTarget.Saf(rootUri, subDocId, sub)
                }
            }
        }

        // 3. Fallback Downloads/kivotos/<platformKey>
        val subPath = "kivotos/$platformKey"
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.Q) {
            DestTarget.MediaStoreDir("${Environment.DIRECTORY_DOWNLOADS}/$subPath")
        } else {
            val dir = File(context.getExternalFilesDir(Environment.DIRECTORY_DOWNLOADS), subPath)
            if (createIfMissing) dir.mkdirs()
            DestTarget.LegacyDir(dir)
        }
    }

    /** Fast inventory of local files (`fileName -> sizeBytes`), skipping directories and `.part` files. */
    private fun scanLocalFiles(target: DestTarget): Map<String, Long> = when (target) {
        is DestTarget.Saf -> scanSafDirectory(target.treeUri, target.parentDocId)
        is DestTarget.MediaStoreDir -> scanMediaStoreDirectory(target.relativePath)
        is DestTarget.LegacyDir -> {
            if (!target.dir.exists()) emptyMap()
            else target.dir.listFiles()
                ?.filter { it.isFile && !it.name.endsWith(PART_SUFFIX) }
                ?.associate { it.name to it.length() }
                .orEmpty()
        }
    }

    private fun scanSafDirectory(treeUri: Uri, parentDocId: String): Map<String, Long> {
        val result = HashMap<String, Long>()
        val childrenUri = DocumentsContract.buildChildDocumentsUriUsingTree(treeUri, parentDocId)
        val projection = arrayOf(
            DocumentsContract.Document.COLUMN_DISPLAY_NAME,
            DocumentsContract.Document.COLUMN_SIZE,
            DocumentsContract.Document.COLUMN_MIME_TYPE,
        )
        runCatching {
            context.contentResolver.query(childrenUri, projection, null, null, null)?.use { cursor ->
                val nameIdx = cursor.getColumnIndex(DocumentsContract.Document.COLUMN_DISPLAY_NAME)
                val sizeIdx = cursor.getColumnIndex(DocumentsContract.Document.COLUMN_SIZE)
                val mimeIdx = cursor.getColumnIndex(DocumentsContract.Document.COLUMN_MIME_TYPE)
                while (cursor.moveToNext()) {
                    val mime = if (mimeIdx >= 0) cursor.getString(mimeIdx) else null
                    if (mime == DocumentsContract.Document.MIME_TYPE_DIR) continue
                    val name = if (nameIdx >= 0) cursor.getString(nameIdx) else null
                    if (name.isNullOrBlank() || name.endsWith(PART_SUFFIX)) continue
                    val size = if (sizeIdx >= 0) cursor.getLong(sizeIdx) else -1L
                    result[name] = size
                }
            }
        }
        return result
    }

    private fun scanMediaStoreDirectory(relativePath: String): Map<String, Long> {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) return emptyMap()
        val result = HashMap<String, Long>()
        val withSlash = if (relativePath.endsWith("/")) relativePath else "$relativePath/"
        val withoutSlash = relativePath.trimEnd('/')
        val projection = arrayOf(
            MediaStore.Downloads.DISPLAY_NAME,
            MediaStore.Downloads.SIZE,
        )
        val selection = "${MediaStore.Downloads.RELATIVE_PATH} = ? OR ${MediaStore.Downloads.RELATIVE_PATH} = ?"
        val args = arrayOf(withSlash, withoutSlash)
        runCatching {
            context.contentResolver.query(
                MediaStore.Downloads.EXTERNAL_CONTENT_URI,
                projection,
                selection,
                args,
                null,
            )?.use { cursor ->
                val nameIdx = cursor.getColumnIndex(MediaStore.Downloads.DISPLAY_NAME)
                val sizeIdx = cursor.getColumnIndex(MediaStore.Downloads.SIZE)
                while (cursor.moveToNext()) {
                    val name = if (nameIdx >= 0) cursor.getString(nameIdx) else null
                    if (name.isNullOrBlank() || name.endsWith(PART_SUFFIX)) continue
                    val size = if (sizeIdx >= 0) cursor.getLong(sizeIdx) else -1L
                    result[name] = size
                }
            }
        }
        return result
    }

    private suspend fun downloadItem(
        item: SyncManifestItemDto,
        target: DestTarget,
        onProgress: (bytesRead: Long, totalBytes: Long) -> Unit,
    ) {
        when (target) {
            is DestTarget.Saf -> downloadToSaf(item, target, onProgress)
            is DestTarget.MediaStoreDir -> downloadToMediaStore(item, target.relativePath, onProgress)
            is DestTarget.LegacyDir -> downloadToLegacyFile(item, target.dir, onProgress)
        }
    }

    private suspend fun downloadToSaf(
        item: SyncManifestItemDto,
        target: DestTarget.Saf,
        onProgress: (Long, Long) -> Unit,
    ) {
        val partName = "${item.fileName}$PART_SUFFIX"
        var partDoc = target.dirDoc.findFile(partName)
        val existingPartBytes = partDoc?.length()?.takeIf { it > 0L && (item.sizeBytes <= 0L || it < item.sizeBytes) } ?: 0L

        api.openRomDownloadResponse(item.id, resumeFrom = existingPartBytes).use { resp ->
            val resumed = resp.code == 206 && existingPartBytes > 0L
            val contentLen = resp.body?.contentLength()?.takeIf { it > 0L } ?: 0L
            val totalExpected = when {
                resumed && contentLen > 0L -> existingPartBytes + contentLen
                contentLen > 0L -> contentLen
                else -> item.sizeBytes
            }
            val input = resp.body?.byteStream() ?: throw IOException("Empty body")

            if (!resumed) {
                partDoc?.delete()
                partDoc = target.dirDoc.createFile("application/octet-stream", partName)
                    ?: throw IOException("Cannot create $partName in SAF folder")
            }
            val activePart = partDoc ?: throw IOException("Missing part document")

            val mode = if (resumed) "wa" else "wt"
            val out = context.contentResolver.openOutputStream(activePart.uri, mode)
                ?: throw IOException("Cannot open SAF output stream")

            out.use { stream ->
                copyWithProgress(
                    input = input,
                    output = stream,
                    initialBytes = if (resumed) existingPartBytes else 0L,
                    totalBytes = totalExpected,
                    onProgress = onProgress,
                )
            }

            // Replace any stale mismatched final file and promote .part -> final fileName.
            target.dirDoc.findFile(item.fileName)?.delete()
            val renamed = runCatching {
                DocumentsContract.renameDocument(context.contentResolver, activePart.uri, item.fileName) != null
            }.getOrDefault(false) || activePart.renameTo(item.fileName)

            if (!renamed) {
                throw IOException("Downloaded but failed to rename $partName to ${item.fileName}")
            }
        }
    }

    private suspend fun downloadToMediaStore(
        item: SyncManifestItemDto,
        relativePath: String,
        onProgress: (Long, Long) -> Unit,
    ) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) {
            throw IOException("MediaStore requires Android 10+")
        }

        // Remove any stale mismatched MediaStore entry with the same name in this folder.
        deleteExistingMediaStoreFile(relativePath, item.fileName)

        val values = ContentValues().apply {
            put(MediaStore.Downloads.DISPLAY_NAME, item.fileName)
            put(MediaStore.Downloads.MIME_TYPE, "application/octet-stream")
            put(MediaStore.Downloads.RELATIVE_PATH, relativePath)
            put(MediaStore.Downloads.IS_PENDING, 1)
        }
        val uri = context.contentResolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
            ?: throw IOException("Failed to create MediaStore entry")

        try {
            api.openRomDownloadResponse(item.id, resumeFrom = 0L).use { resp ->
                val total = resp.body?.contentLength()?.takeIf { it > 0L } ?: item.sizeBytes
                val input = resp.body?.byteStream() ?: throw IOException("Empty body")
                val out = context.contentResolver.openOutputStream(uri)
                    ?: throw IOException("Failed to open MediaStore output stream")
                out.use { stream ->
                    copyWithProgress(input, stream, 0L, total, onProgress)
                }
            }
            val doneValues = ContentValues().apply {
                put(MediaStore.Downloads.IS_PENDING, 0)
            }
            context.contentResolver.update(uri, doneValues, null, null)
        } catch (e: Throwable) {
            // Clean up pending entry on cancellation or failure so no partial file appears as complete.
            runCatching { context.contentResolver.delete(uri, null, null) }
            throw e
        }
    }

    private fun deleteExistingMediaStoreFile(relativePath: String, fileName: String) {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) return
        val withSlash = if (relativePath.endsWith("/")) relativePath else "$relativePath/"
        val withoutSlash = relativePath.trimEnd('/')
        val selection = "${MediaStore.Downloads.DISPLAY_NAME} = ? AND (${MediaStore.Downloads.RELATIVE_PATH} = ? OR ${MediaStore.Downloads.RELATIVE_PATH} = ?)"
        val args = arrayOf(fileName, withSlash, withoutSlash)
        runCatching {
            context.contentResolver.query(
                MediaStore.Downloads.EXTERNAL_CONTENT_URI,
                arrayOf(MediaStore.Downloads._ID),
                selection,
                args,
                null,
            )?.use { cursor ->
                val idIdx = cursor.getColumnIndex(MediaStore.Downloads._ID)
                while (cursor.moveToNext()) {
                    if (idIdx >= 0) {
                        val id = cursor.getLong(idIdx)
                        val rowUri = ContentUris.withAppendedId(MediaStore.Downloads.EXTERNAL_CONTENT_URI, id)
                        context.contentResolver.delete(rowUri, null, null)
                    }
                }
            }
        }
    }

    private suspend fun downloadToLegacyFile(
        item: SyncManifestItemDto,
        dir: File,
        onProgress: (Long, Long) -> Unit,
    ) {
        dir.mkdirs()
        val partFile = File(dir, "${item.fileName}$PART_SUFFIX")
        val finalFile = File(dir, item.fileName)
        val existingPart = if (partFile.exists() && partFile.length() > 0L && (item.sizeBytes <= 0L || partFile.length() < item.sizeBytes)) {
            partFile.length()
        } else {
            0L
        }

        api.openRomDownloadResponse(item.id, resumeFrom = existingPart).use { resp ->
            val resumed = resp.code == 206 && existingPart > 0L
            val contentLen = resp.body?.contentLength()?.takeIf { it > 0L } ?: 0L
            val totalExpected = when {
                resumed && contentLen > 0L -> existingPart + contentLen
                contentLen > 0L -> contentLen
                else -> item.sizeBytes
            }
            val input = resp.body?.byteStream() ?: throw IOException("Empty body")
            FileOutputStream(partFile, resumed).use { out ->
                copyWithProgress(
                    input = input,
                    output = out,
                    initialBytes = if (resumed) existingPart else 0L,
                    totalBytes = totalExpected,
                    onProgress = onProgress,
                )
            }
            if (finalFile.exists()) finalFile.delete()
            if (!partFile.renameTo(finalFile)) {
                throw IOException("Failed to rename ${partFile.name} to ${finalFile.name}")
            }
        }
    }

    private suspend fun copyWithProgress(
        input: java.io.InputStream,
        output: java.io.OutputStream,
        initialBytes: Long,
        totalBytes: Long,
        onProgress: (Long, Long) -> Unit,
    ) {
        val buf = ByteArray(64 * 1024)
        var readTotal = initialBytes
        var lastEmit = 0L
        while (true) {
            coroutineContext.ensureActive()
            val n = input.read(buf)
            if (n <= 0) break
            output.write(buf, 0, n)
            readTotal += n
            val now = System.currentTimeMillis()
            if (now - lastEmit > 150L) {
                lastEmit = now
                onProgress(readTotal, totalBytes.coerceAtLeast(readTotal))
            }
        }
        output.flush()
        onProgress(readTotal, totalBytes.coerceAtLeast(readTotal))
    }

    companion object {
        private const val PART_SUFFIX = ".kivotos.part"
    }
}
