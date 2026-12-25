package me.alpefe.kivotos.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import me.alpefe.kivotos.data.PlatformDto
import me.alpefe.kivotos.data.SyncConfig
import me.alpefe.kivotos.data.SyncFolderDto
import me.alpefe.kivotos.data.SyncPhase
import me.alpefe.kivotos.data.SyncPlan
import me.alpefe.kivotos.data.SyncRunState
import me.alpefe.kivotos.data.SyncScopeMode
import me.alpefe.kivotos.data.formatBytes
import me.alpefe.kivotos.data.platformGlyph
import me.alpefe.kivotos.ui.components.DsHinge
import me.alpefe.kivotos.ui.components.DsKeyButton
import me.alpefe.kivotos.ui.components.DsPill
import me.alpefe.kivotos.ui.components.DsTile
import me.alpefe.kivotos.ui.components.DsTopScreen
import me.alpefe.kivotos.ui.theme.ArkPixelFamily
import me.alpefe.kivotos.ui.theme.LocalKivotosColors
import me.alpefe.kivotos.ui.theme.OpenMonoCondFamily
import me.alpefe.kivotos.ui.theme.OpenMonoFamily
import me.alpefe.kivotos.ui.theme.platformPillColors
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

@Composable
fun SyncScreen(
    config: SyncConfig,
    platforms: List<PlatformDto>,
    folders: List<SyncFolderDto>,
    loadingFolders: Boolean,
    plan: SyncPlan?,
    checkingPlan: Boolean,
    runState: SyncRunState,
    syncRootFolderSet: Boolean,
    hasPlatformSaf: (String) -> Boolean,
    onUpdateConfig: (SyncConfig) -> Unit,
    onPickSyncRootFolder: () -> Unit,
    onClearSyncRootFolder: () -> Unit,
    onPickPlatformFolder: (String) -> Unit,
    onRefreshFoldersAndPlan: () -> Unit,
    onStartSync: () -> Unit,
    onCancelSync: () -> Unit,
    onBrowsePlatforms: () -> Unit,
) {
    val c = LocalKivotosColors.current
    val realPlatforms = remember(platforms) { platforms.filter { !it.isCollection } }
    val isBusy = runState.phase == SyncPhase.PLANNING || runState.phase == SyncPhase.SYNCING
    var folderQuery by remember { mutableStateOf("") }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.bg)
            .verticalScroll(rememberScrollState()),
    ) {
        DsTopScreen {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    if (config.enabled) {
                        DsPill("SYNC ON", c.limeBg, c.limeInk)
                        DsPill("SERVER → MÓVIL", c.tealBg, c.tealInk)
                        if (config.autoBackground) {
                            DsPill("AUTO ${config.intervalHours}H", c.violetBg, c.violetInk)
                        }
                    } else {
                        DsPill("SYNC OFF", c.bandBg, c.muted)
                        DsPill("OPCIONAL", c.surface, c.muted)
                    }
                }
                if (config.enabled && !isBusy) {
                    DsKeyButton(
                        text = "Desactivar",
                        onClick = { onUpdateConfig(config.copy(enabled = false, autoBackground = false)) },
                    )
                }
            }

            Spacer(Modifier.height(8.dp))
            Text(
                text = "Sincronización ROMs",
                fontFamily = ArkPixelFamily,
                fontSize = 20.sp,
                color = c.ink,
            )
            Spacer(Modifier.height(4.dp))

            if (!config.enabled) {
                Text(
                    text = "Proceso totalmente opcional (Servidor → Móvil). Desactivado por defecto: tus descargas manuales siguen funcionando igual.",
                    fontFamily = OpenMonoFamily,
                    fontSize = 12.sp,
                    color = c.inkSoft,
                )
                Spacer(Modifier.height(12.dp))
                DsKeyButton(
                    text = "▶ Activar sincronización opcional",
                    accent = true,
                    modifier = Modifier.fillMaxWidth(),
                    onClick = { onUpdateConfig(config.copy(enabled = true)) },
                )
            } else {
                val statusText = when {
                    isBusy -> runState.message
                        ?: "${runState.completedFiles}/${runState.totalFiles} · ${runState.currentFile}"
                    checkingPlan -> "Comprobando ROMs locales frente al servidor…"
                    plan != null -> {
                        if (plan.toDownload.isEmpty()) {
                            if (plan.totalRemote == 0) "Selecciona sistemas, carpetas, ROMs o activa 'Automático todo'."
                            else "Al día · ${plan.alreadyLocal} ROM(s) ya en el dispositivo."
                        } else {
                            "${plan.toDownload.size} pendiente(s) (${formatBytes(plan.bytesToDownload)}) · ${plan.alreadyLocal} ya locales"
                        }
                    }
                    else -> config.lastSyncSummary ?: "Listo para comprobar o sincronizar."
                }
                Text(
                    text = statusText,
                    fontFamily = OpenMonoFamily,
                    fontSize = 12.sp,
                    color = if (runState.phase == SyncPhase.ERROR) c.dangerInk else c.inkSoft,
                )

                config.lastSyncAtMs?.let { ts ->
                    val formatted = remember(ts) {
                        SimpleDateFormat("dd/MM HH:mm", Locale.getDefault()).format(Date(ts))
                    }
                    Spacer(Modifier.height(2.dp))
                    Text(
                        text = "Última sync ($formatted): ${config.lastSyncSummary.orEmpty()}",
                        fontFamily = OpenMonoFamily,
                        fontSize = 10.sp,
                        color = c.muted,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                    )
                }

                if (isBusy) {
                    Spacer(Modifier.height(10.dp))
                    LinearProgressIndicator(
                        progress = { runState.overallFraction },
                        modifier = Modifier
                            .fillMaxWidth()
                            .height(7.dp)
                            .clip(RoundedCornerShape(99.dp)),
                        color = c.accentBlue,
                        trackColor = c.bandBg,
                    )
                    Spacer(Modifier.height(4.dp))
                    if (runState.currentFile.isNotBlank()) {
                        Text(
                            text = "[${runState.currentPlatform}] ${runState.currentFile}",
                            fontFamily = OpenMonoFamily,
                            fontSize = 11.sp,
                            color = c.ink,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            text = "${runState.completedFiles}/${runState.totalFiles} · ${formatBytes(runState.totalBytesDone)} / ${formatBytes(runState.totalBytesAll)}",
                            fontFamily = OpenMonoFamily,
                            fontSize = 10.sp,
                            color = c.muted,
                        )
                    }
                    Spacer(Modifier.height(10.dp))
                    DsKeyButton(
                        text = "✕ Cancelar sincronización",
                        modifier = Modifier.fillMaxWidth(),
                        onClick = onCancelSync,
                    )
                } else {
                    if (runState.phase == SyncPhase.DONE && !runState.message.isNullOrBlank()) {
                        Spacer(Modifier.height(6.dp))
                        Text(
                            text = "✓ ${runState.message}",
                            fontFamily = OpenMonoFamily,
                            fontSize = 11.sp,
                            color = c.ledGreen,
                        )
                    }
                    Spacer(Modifier.height(10.dp))
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        DsKeyButton(
                            text = "▶ Sincronizar ahora",
                            accent = true,
                            enabled = config.hasAnySelection(),
                            modifier = Modifier.weight(1f),
                            onClick = onStartSync,
                        )
                        DsKeyButton(
                            text = if (checkingPlan) "…" else "↻ Comprobar",
                            enabled = !checkingPlan,
                            onClick = onRefreshFoldersAndPlan,
                        )
                    }
                }
            }
        }

        if (!config.enabled) {
            DsHinge("Modo manual disponible")
            Column(
                modifier = Modifier.padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                DsTile(modifier = Modifier.fillMaxWidth()) {
                    Text(
                        text = "SIN COMPROMISO",
                        fontFamily = OpenMonoCondFamily,
                        fontWeight = FontWeight.Bold,
                        fontSize = 11.sp,
                        color = c.muted,
                    )
                    Spacer(Modifier.height(6.dp))
                    Text(
                        text = "• Siempre de Servidor → Móvil (no borra tus ROMs locales).\n• Elige carpetas concretas del servidor, sistemas completos o ROMs individuales.\n• Funciona bajo demanda o automático en segundo plano (Wi-Fi / LAN).",
                        fontFamily = OpenMonoFamily,
                        fontSize = 12.sp,
                        color = c.inkSoft,
                    )
                }
            }
            return
        }

        DsHinge("Touch Deck · Alcance y Automatización")

        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            // 1. Scope mode: Manual selection vs Auto-all
            DsTile(modifier = Modifier.fillMaxWidth()) {
                Text(
                    text = "ALCANCE DE SINCRONIZACIÓN",
                    fontFamily = OpenMonoCondFamily,
                    fontWeight = FontWeight.Bold,
                    fontSize = 11.sp,
                    color = c.muted,
                )
                Spacer(Modifier.height(8.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    DsKeyButton(
                        text = "Selección",
                        primary = config.scopeMode == SyncScopeMode.SELECTED,
                        modifier = Modifier.weight(1f),
                        onClick = { onUpdateConfig(config.copy(scopeMode = SyncScopeMode.SELECTED)) },
                    )
                    DsKeyButton(
                        text = "Automático todo",
                        primary = config.scopeMode == SyncScopeMode.ALL,
                        modifier = Modifier.weight(1f),
                        onClick = { onUpdateConfig(config.copy(scopeMode = SyncScopeMode.ALL)) },
                    )
                }
                Spacer(Modifier.height(6.dp))
                Text(
                    text = if (config.scopeMode == SyncScopeMode.ALL) {
                        "Sincroniza toda la biblioteca del servidor automáticamente, organizando por carpeta de plataforma."
                    } else {
                        "Sincroniza solo los sistemas, carpetas del servidor y ROMs concretas que marques abajo."
                    },
                    fontFamily = OpenMonoFamily,
                    fontSize = 11.sp,
                    color = c.muted,
                )
                Spacer(Modifier.height(8.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    DsKeyButton(
                        text = "Solo juegos",
                        primary = !config.includeMods,
                        modifier = Modifier.weight(1f),
                        onClick = { onUpdateConfig(config.copy(includeMods = false)) },
                    )
                    DsKeyButton(
                        text = "Juegos + Mods",
                        primary = config.includeMods,
                        modifier = Modifier.weight(1f),
                        onClick = { onUpdateConfig(config.copy(includeMods = true)) },
                    )
                }
            }

            // 2. Destination root folder
            DsTile(modifier = Modifier.fillMaxWidth()) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = "CARPETA RAÍZ DE DESTINO (OPCIONAL)",
                            fontFamily = OpenMonoCondFamily,
                            fontWeight = FontWeight.Bold,
                            fontSize = 11.sp,
                            color = c.muted,
                        )
                        Text(
                            text = if (syncRootFolderSet) "Carpeta SAF raíz configurada (<raíz>/<sistema>/)"
                            else "Por defecto: Downloads/kivotos/<sistema>/",
                            fontFamily = OpenMonoFamily,
                            fontSize = 11.sp,
                            color = if (syncRootFolderSet) c.ledGreen else c.inkSoft,
                        )
                    }
                }
                Spacer(Modifier.height(4.dp))
                Text(
                    text = "Las carpetas SAF de emulador asignadas a una consola concreta siempre tienen prioridad.",
                    fontFamily = OpenMonoFamily,
                    fontSize = 10.sp,
                    color = c.muted,
                )
                Spacer(Modifier.height(8.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    DsKeyButton(
                        text = if (syncRootFolderSet) "Cambiar carpeta raíz" else "Elegir carpeta raíz",
                        onClick = onPickSyncRootFolder,
                    )
                    if (syncRootFolderSet) {
                        DsKeyButton(
                            text = "Quitar",
                            onClick = onClearSyncRootFolder,
                        )
                    }
                }
            }

            // 3. Optional background automatic sync
            DsTile(modifier = Modifier.fillMaxWidth()) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Column(modifier = Modifier.weight(1f)) {
                        Text(
                            text = "AUTOMÁTICO EN SEGUNDO PLANO",
                            fontFamily = OpenMonoCondFamily,
                            fontWeight = FontWeight.Bold,
                            fontSize = 11.sp,
                            color = c.muted,
                        )
                        Text(
                            text = if (config.autoBackground) "Activo cada ${config.intervalHours}h"
                            else "Solo manual (no corre en segundo plano)",
                            fontFamily = OpenMonoFamily,
                            fontSize = 11.sp,
                            color = if (config.autoBackground) c.ledGreen else c.inkSoft,
                        )
                    }
                    DsKeyButton(
                        text = if (config.autoBackground) "ON" else "OFF",
                        primary = config.autoBackground,
                        onClick = { onUpdateConfig(config.copy(autoBackground = !config.autoBackground)) },
                    )
                }

                if (config.autoBackground) {
                    Spacer(Modifier.height(10.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        for (h in listOf(6, 12, 24)) {
                            DsKeyButton(
                                text = "${h}h",
                                primary = config.intervalHours == h,
                                modifier = Modifier.weight(1f),
                                onClick = { onUpdateConfig(config.copy(intervalHours = h)) },
                            )
                        }
                    }
                    Spacer(Modifier.height(8.dp))
                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                        DsKeyButton(
                            text = if (config.wifiOnly) "Solo Wi-Fi ✓" else "Cualquier red",
                            primary = config.wifiOnly,
                            modifier = Modifier.weight(1f),
                            onClick = { onUpdateConfig(config.copy(wifiOnly = !config.wifiOnly)) },
                        )
                        DsKeyButton(
                            text = if (config.lanOnly) "Solo LAN ✓" else "LAN/TS/DNS",
                            primary = config.lanOnly,
                            modifier = Modifier.weight(1f),
                            onClick = { onUpdateConfig(config.copy(lanOnly = !config.lanOnly)) },
                        )
                    }
                }
            }

            if (config.scopeMode == SyncScopeMode.SELECTED) {
                // 4. Systems / Platforms picker
                DsTile(modifier = Modifier.fillMaxWidth()) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "SISTEMAS (${config.selectedPlatforms.size}/${realPlatforms.size})",
                            fontFamily = OpenMonoCondFamily,
                            fontWeight = FontWeight.Bold,
                            fontSize = 11.sp,
                            color = c.muted,
                        )
                        if (config.selectedPlatforms.isNotEmpty()) {
                            DsKeyButton(
                                text = "Limpiar",
                                onClick = { onUpdateConfig(config.copy(selectedPlatforms = emptySet())) },
                            )
                        }
                    }
                    Spacer(Modifier.height(8.dp))
                    if (realPlatforms.isEmpty()) {
                        Text(
                            text = "No hay sistemas indexados todavía.",
                            fontFamily = OpenMonoFamily,
                            fontSize = 12.sp,
                            color = c.muted,
                        )
                    } else {
                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            for (p in realPlatforms) {
                                val selected = p.key in config.selectedPlatforms
                                val (pBg, pFg) = platformPillColors(p.key, c)
                                val safSet = hasPlatformSaf(p.key)
                                DsTile(
                                    modifier = Modifier.fillMaxWidth(),
                                    selected = selected,
                                    onClick = {
                                        val next = config.selectedPlatforms.toMutableSet()
                                        if (selected) next.remove(p.key) else next.add(p.key)
                                        onUpdateConfig(config.copy(selectedPlatforms = next))
                                    },
                                ) {
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Column(modifier = Modifier.weight(1f)) {
                                            Row(
                                                horizontalArrangement = Arrangement.spacedBy(6.dp),
                                                verticalAlignment = Alignment.CenterVertically,
                                            ) {
                                                DsPill(platformGlyph(p.key, p.displayName), pBg, pFg)
                                                if (selected) DsPill("SYNC ✓", c.limeBg, c.limeInk)
                                            }
                                            Spacer(Modifier.height(4.dp))
                                            Text(
                                                text = p.displayName,
                                                fontFamily = ArkPixelFamily,
                                                fontSize = 13.sp,
                                                color = c.ink,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                            Text(
                                                text = "${p.gameCount} juegos" + if (p.modCount > 0) " · ${p.modCount} mods" else "",
                                                fontFamily = OpenMonoFamily,
                                                fontSize = 11.sp,
                                                color = c.muted,
                                            )
                                        }
                                        DsKeyButton(
                                            text = if (safSet) "SAF ✓" else "Carpeta",
                                            onClick = { onPickPlatformFolder(p.key) },
                                        )
                                    }
                                }
                            }
                        }
                    }
                }

                // 5. Server concrete folders picker
                DsTile(modifier = Modifier.fillMaxWidth()) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "CARPETAS DEL SERVIDOR (${config.selectedFolders.size})",
                            fontFamily = OpenMonoCondFamily,
                            fontWeight = FontWeight.Bold,
                            fontSize = 11.sp,
                            color = c.muted,
                        )
                        if (config.selectedFolders.isNotEmpty()) {
                            DsKeyButton(
                                text = "Limpiar",
                                onClick = { onUpdateConfig(config.copy(selectedFolders = emptySet())) },
                            )
                        }
                    }
                    Spacer(Modifier.height(8.dp))
                    if (folders.size > 6) {
                        OutlinedTextField(
                            value = folderQuery,
                            onValueChange = { folderQuery = it },
                            modifier = Modifier.fillMaxWidth(),
                            singleLine = true,
                            placeholder = { Text("Filtrar carpetas…", fontFamily = OpenMonoFamily, fontSize = 11.sp) },
                            shape = RoundedCornerShape(10.dp),
                            colors = OutlinedTextFieldDefaults.colors(
                                focusedBorderColor = c.accentBlue,
                                unfocusedBorderColor = c.bezel,
                                focusedTextColor = c.ink,
                                unfocusedTextColor = c.ink,
                                focusedContainerColor = c.tileBg,
                                unfocusedContainerColor = c.surface,
                            ),
                        )
                        Spacer(Modifier.height(8.dp))
                    }
                    if (loadingFolders) {
                        Text("Cargando carpetas del servidor…", fontFamily = OpenMonoFamily, fontSize = 12.sp, color = c.muted)
                    } else if (folders.isEmpty()) {
                        Text(
                            text = "No se encontraron carpetas indexadas en el servidor.",
                            fontFamily = OpenMonoFamily,
                            fontSize = 12.sp,
                            color = c.muted,
                        )
                    } else {
                        val filtered = remember(folders, folderQuery) {
                            val q = folderQuery.trim().lowercase()
                            if (q.isEmpty()) folders
                            else folders.filter {
                                it.displayName.lowercase().contains(q) ||
                                    it.folderPath.lowercase().contains(q)
                            }
                        }
                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            for (folder in filtered) {
                                val selected = folder.key in config.selectedFolders
                                DsTile(
                                    modifier = Modifier.fillMaxWidth(),
                                    selected = selected,
                                    onClick = {
                                        val next = config.selectedFolders.toMutableSet()
                                        if (selected) next.remove(folder.key) else next.add(folder.key)
                                        onUpdateConfig(config.copy(selectedFolders = next))
                                    },
                                ) {
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                            DsPill(
                                                if (folder.folderPath.isEmpty()) "RAÍZ" else "CARPETA",
                                                c.bandBg,
                                                c.muted,
                                            )
                                            if (selected) DsPill("SYNC ✓", c.limeBg, c.limeInk)
                                        }
                                        Text(
                                            text = formatBytes(folder.totalBytes),
                                            fontFamily = OpenMonoFamily,
                                            fontSize = 11.sp,
                                            color = c.muted,
                                        )
                                    }
                                    Spacer(Modifier.height(4.dp))
                                    Text(
                                        text = folder.displayName,
                                        fontFamily = ArkPixelFamily,
                                        fontSize = 13.sp,
                                        color = c.ink,
                                        maxLines = 2,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(
                                        text = "${folder.gameCount} juegos" +
                                            (if (folder.modCount > 0) " · ${folder.modCount} mods" else ""),
                                        fontFamily = OpenMonoFamily,
                                        fontSize = 11.sp,
                                        color = c.muted,
                                    )
                                }
                            }
                        }
                    }
                }

                // 6. Pinned individual ROMs
                DsTile(modifier = Modifier.fillMaxWidth()) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "ROMS CONCRETAS (${config.pinnedRoms.size})",
                            fontFamily = OpenMonoCondFamily,
                            fontWeight = FontWeight.Bold,
                            fontSize = 11.sp,
                            color = c.muted,
                        )
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            DsKeyButton(text = "+ Elegir", onClick = onBrowsePlatforms)
                            if (config.pinnedRoms.isNotEmpty()) {
                                DsKeyButton(
                                    text = "Limpiar",
                                    onClick = { onUpdateConfig(config.copy(pinnedRoms = emptyList())) },
                                )
                            }
                        }
                    }
                    Spacer(Modifier.height(8.dp))
                    if (config.pinnedRoms.isEmpty()) {
                        Text(
                            text = "Abre cualquier sistema y pulsa 'Seleccionar' para elegir ROMs concretas (o marca ☆ Sync en la ficha de un juego).",
                            fontFamily = OpenMonoFamily,
                            fontSize = 11.sp,
                            color = c.muted,
                        )
                    } else {
                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            for (rom in config.pinnedRoms) {
                                val (pBg, pFg) = platformPillColors(rom.platformKey, c)
                                DsTile(modifier = Modifier.fillMaxWidth()) {
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Column(modifier = Modifier.weight(1f)) {
                                            DsPill(platformGlyph(rom.platformKey, rom.platformKey), pBg, pFg)
                                            Spacer(Modifier.height(4.dp))
                                            Text(
                                                text = rom.title,
                                                fontFamily = ArkPixelFamily,
                                                fontSize = 13.sp,
                                                color = c.ink,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                            Text(
                                                text = "${rom.fileName} · ${formatBytes(rom.sizeBytes)}",
                                                fontFamily = OpenMonoFamily,
                                                fontSize = 10.sp,
                                                color = c.muted,
                                                maxLines = 1,
                                                overflow = TextOverflow.Ellipsis,
                                            )
                                        }
                                        DsKeyButton(
                                            text = "✕",
                                            onClick = {
                                                onUpdateConfig(
                                                    config.copy(
                                                        pinnedRoms = config.pinnedRoms.filterNot { it.id == rom.id },
                                                    ),
                                                )
                                            },
                                        )
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
