package me.alpefe.kivotos.ui.screens

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.grid.GridCells
import androidx.compose.foundation.lazy.grid.LazyVerticalGrid
import androidx.compose.foundation.lazy.grid.items
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import coil.ImageLoader
import coil.compose.AsyncImage
import me.alpefe.kivotos.data.DownloadState
import me.alpefe.kivotos.data.GameDto
import me.alpefe.kivotos.data.MetadataStatsDto
import me.alpefe.kivotos.data.PlatformDto
import me.alpefe.kivotos.data.SyncPhase
import me.alpefe.kivotos.data.SyncRunState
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
import me.alpefe.kivotos.ui.theme.modPillColors
import me.alpefe.kivotos.ui.theme.platformPillColors

@Composable
fun HomeScreen(
    platforms: List<PlatformDto>,
    stats: MetadataStatsDto?,
    loading: Boolean,
    error: String?,
    onOpenPlatform: (PlatformDto) -> Unit,
    onOpenMods: () -> Unit,
    onRefresh: () -> Unit,
) {
    val c = LocalKivotosColors.current
    val regular = platforms.filter { !it.isCollection }
    val collections = platforms.filter { it.isCollection && it.key != "mods" }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.bg),
    ) {
        DsTopScreen {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Column(modifier = Modifier.weight(1f)) {
                    DsPill("HOME MENU", c.coralBg, c.coralInk)
                    Spacer(Modifier.height(6.dp))
                    Text(
                        text = "kivotos",
                        fontFamily = ArkPixelFamily,
                        fontSize = 22.sp,
                        color = c.ink,
                    )
                }
                DsKeyButton(text = "↻", onClick = onRefresh)
            }
            Spacer(Modifier.height(10.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                StatChip("SYS", regular.size.toString(), Modifier.weight(1f))
                StatChip("GAMES", (stats?.totalGames ?: regular.sumOf { it.gameCount }).toString(), Modifier.weight(1f))
                StatChip("MODS", (stats?.totalMods ?: 0L).toString(), Modifier.weight(1f))
                StatChip("ART", (stats?.withCover ?: 0L).toString(), Modifier.weight(1f))
            }
        }

        DsHinge("Touch Deck · Systems")

        if (loading) {
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Text("Cargando biblioteca…", fontFamily = OpenMonoFamily, color = c.muted)
            }
        } else if (!error.isNullOrBlank()) {
            Column(Modifier.padding(14.dp), verticalArrangement = Arrangement.spacedBy(10.dp)) {
                Text(error, fontFamily = OpenMonoFamily, fontSize = 12.sp, color = c.dangerInk)
                DsKeyButton(text = "Reintentar", onClick = onRefresh)
            }
        } else {
            LazyVerticalGrid(
                columns = GridCells.Fixed(2),
                contentPadding = PaddingValues(14.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                items(regular, key = { it.key }) { p ->
                    val (pillBg, pillFg) = platformPillColors(p.key, c)
                    DsTile(onClick = { onOpenPlatform(p) }) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            DsPill(platformGlyph(p.key, p.displayName), pillBg, pillFg)
                            if (p.modCount > 0) {
                                DsPill("${p.modCount}m", c.violetBg, c.violetInk)
                            }
                        }
                        Spacer(Modifier.height(10.dp))
                        Text(
                            text = p.displayName,
                            fontFamily = ArkPixelFamily,
                            fontSize = 13.sp,
                            color = c.ink,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Spacer(Modifier.height(4.dp))
                        Text(
                            text = "${p.gameCount} games",
                            fontFamily = OpenMonoFamily,
                            fontSize = 11.sp,
                            color = c.muted,
                        )
                    }
                }

                items(collections, key = { "col_${it.key}" }) { col ->
                    val (pillBg, pillFg) = platformPillColors(col.key, c)
                    DsTile(onClick = { onOpenPlatform(col) }) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            DsPill(platformGlyph(col.key, col.displayName), pillBg, pillFg)
                            DsPill("FOLDER", c.bandBg, c.muted)
                        }
                        Spacer(Modifier.height(10.dp))
                        Text(
                            text = col.displayName,
                            fontFamily = ArkPixelFamily,
                            fontSize = 13.sp,
                            color = c.ink,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Spacer(Modifier.height(4.dp))
                        Text(
                            text = "${col.gameCount} titles",
                            fontFamily = OpenMonoFamily,
                            fontSize = 11.sp,
                            color = c.muted,
                        )
                    }
                }

                item(key = "mods_folder") {
                    DsTile(onClick = onOpenMods) {
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                        ) {
                            DsPill("MOD", c.violetBg, c.violetInk)
                            DsPill("ADD-ON", c.bandBg, c.muted)
                        }
                        Spacer(Modifier.height(10.dp))
                        Text(
                            text = "Mods & Hacks",
                            fontFamily = ArkPixelFamily,
                            fontSize = 13.sp,
                            color = c.ink,
                        )
                        Spacer(Modifier.height(4.dp))
                        Text(
                            text = "${stats?.totalMods ?: 0} items",
                            fontFamily = OpenMonoFamily,
                            fontSize = 11.sp,
                            color = c.muted,
                        )
                    }
                }
            }
        }
    }
}

@Composable
private fun StatChip(label: String, value: String, modifier: Modifier = Modifier) {
    val c = LocalKivotosColors.current
    Column(
        modifier = modifier
            .clip(RoundedCornerShape(10.dp))
            .background(c.tileBg)
            .border(1.dp, c.bezel, RoundedCornerShape(10.dp))
            .padding(vertical = 6.dp, horizontal = 8.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
    ) {
        Text(label, fontFamily = OpenMonoCondFamily, fontWeight = FontWeight.Bold, fontSize = 9.sp, color = c.muted)
        Text(value, fontFamily = ArkPixelFamily, fontSize = 15.sp, color = c.ink)
    }
}

@Composable
fun PlatformScreen(
    platform: PlatformDto,
    games: List<GameDto>,
    search: String,
    kindFilter: String,
    safFolderSet: Boolean,
    loading: Boolean,
    selectionMode: Boolean,
    selectedGameIds: Set<Long>,
    pinnedSyncIds: Set<Long>,
    syncRunState: SyncRunState,
    imageLoader: ImageLoader,
    mediaUrl: (String?) -> String?,
    onBack: () -> Unit,
    onSearchChange: (String) -> Unit,
    onKindChange: (String) -> Unit,
    onPickEmulatorFolder: () -> Unit,
    onToggleSelectionMode: () -> Unit,
    onToggleSelectGame: (GameDto) -> Unit,
    onSelectAllVisible: () -> Unit,
    onClearSelection: () -> Unit,
    onSyncSelectedNow: () -> Unit,
    onAddSelectedToSyncList: () -> Unit,
    onCancelSync: () -> Unit,
    onOpenGame: (GameDto) -> Unit,
) {
    val c = LocalKivotosColors.current
    val (pillBg, pillFg) = platformPillColors(platform.key, c)
    val isSyncBusy = syncRunState.phase == SyncPhase.PLANNING || syncRunState.phase == SyncPhase.SYNCING

    Column(modifier = Modifier.fillMaxSize().background(c.bg)) {
        DsTopScreen {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                DsKeyButton(text = "← HOME", onClick = onBack)
                Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    DsKeyButton(
                        text = if (selectionMode) "Listo" else "Seleccionar",
                        primary = selectionMode,
                        onClick = onToggleSelectionMode,
                    )
                    DsKeyButton(
                        text = if (safFolderSet) "SAF ✓" else "Carpeta",
                        onClick = onPickEmulatorFolder,
                    )
                }
            }
            Spacer(Modifier.height(10.dp))
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                DsPill(platformGlyph(platform.key, platform.displayName), pillBg, pillFg)
                Text(
                    text = platform.displayName,
                    fontFamily = ArkPixelFamily,
                    fontSize = 18.sp,
                    color = c.ink,
                    maxLines = 1,
                    overflow = TextOverflow.Ellipsis,
                )
            }
            Spacer(Modifier.height(8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                for ((k, lbl) in listOf("game" to "Games", "mod" to "Mods", "all" to "All")) {
                    DsKeyButton(
                        text = lbl,
                        primary = kindFilter == k,
                        onClick = { onKindChange(k) },
                    )
                }
            }

            if (selectionMode) {
                Spacer(Modifier.height(10.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(6.dp),
                ) {
                    DsKeyButton(text = "Todas", onClick = onSelectAllVisible)
                    DsKeyButton(text = "Ninguna", onClick = onClearSelection)
                    DsKeyButton(
                        text = "+ Sync (${selectedGameIds.size})",
                        enabled = selectedGameIds.isNotEmpty(),
                        modifier = Modifier.weight(1f),
                        onClick = onAddSelectedToSyncList,
                    )
                }
                Spacer(Modifier.height(6.dp))
                DsKeyButton(
                    text = "▶ Sincronizar selección (${selectedGameIds.size})",
                    accent = true,
                    enabled = selectedGameIds.isNotEmpty() && !isSyncBusy,
                    modifier = Modifier.fillMaxWidth(),
                    onClick = onSyncSelectedNow,
                )
            }

            if (isSyncBusy) {
                Spacer(Modifier.height(8.dp))
                LinearProgressIndicator(
                    progress = { syncRunState.overallFraction },
                    modifier = Modifier.fillMaxWidth().height(6.dp).clip(RoundedCornerShape(99.dp)),
                    color = c.accentBlue,
                    trackColor = c.bandBg,
                )
                Spacer(Modifier.height(4.dp))
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.SpaceBetween,
                    verticalAlignment = Alignment.CenterVertically,
                ) {
                    Text(
                        text = "${syncRunState.completedFiles}/${syncRunState.totalFiles} · ${syncRunState.currentFile.ifBlank { syncRunState.message.orEmpty() }}",
                        fontFamily = OpenMonoFamily,
                        fontSize = 10.sp,
                        color = c.muted,
                        maxLines = 1,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.weight(1f),
                    )
                    Spacer(Modifier.width(6.dp))
                    DsKeyButton(text = "✕", onClick = onCancelSync)
                }
            } else if ((syncRunState.phase == SyncPhase.DONE || syncRunState.phase == SyncPhase.ERROR) && !syncRunState.message.isNullOrBlank()) {
                Spacer(Modifier.height(6.dp))
                Text(
                    text = syncRunState.message,
                    fontFamily = OpenMonoFamily,
                    fontSize = 11.sp,
                    color = if (syncRunState.phase == SyncPhase.ERROR) c.dangerInk else c.ledGreen,
                    maxLines = 2,
                    overflow = TextOverflow.Ellipsis,
                )
            }
        }

        DsHinge(
            if (selectionMode) "Selección · ${selectedGameIds.size} marcadas"
            else "Touch Deck · ${games.size} Cartridges",
        )

        OutlinedTextField(
            value = search,
            onValueChange = onSearchChange,
            modifier = Modifier
                .fillMaxWidth()
                .padding(horizontal = 14.dp, vertical = 8.dp),
            singleLine = true,
            placeholder = { Text("Buscar juego o archivo…", fontFamily = OpenMonoFamily, fontSize = 12.sp) },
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

        if (loading) {
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Text("Cargando…", fontFamily = OpenMonoFamily, color = c.muted)
            }
        } else {
            LazyVerticalGrid(
                columns = GridCells.Fixed(2),
                contentPadding = PaddingValues(14.dp),
                horizontalArrangement = Arrangement.spacedBy(10.dp),
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                items(games, key = { it.id }) { g ->
                    val isSelected = selectionMode && g.id in selectedGameIds
                    val isPinned = g.id in pinnedSyncIds
                    DsTile(
                        selected = isSelected,
                        onClick = {
                            if (selectionMode) onToggleSelectGame(g) else onOpenGame(g)
                        },
                    ) {
                        Box(
                            modifier = Modifier
                                .fillMaxWidth()
                                .aspectRatio(2f / 3f)
                                .clip(RoundedCornerShape(9.dp))
                                .background(c.bandBg)
                                .border(1.dp, c.bezel, RoundedCornerShape(9.dp)),
                        ) {
                            val cover = mediaUrl(g.metadata?.coverUrl)
                            if (cover != null) {
                                AsyncImage(
                                    model = cover,
                                    imageLoader = imageLoader,
                                    contentDescription = g.bestTitle,
                                    contentScale = ContentScale.Crop,
                                    modifier = Modifier.fillMaxSize(),
                                )
                            } else {
                                Column(
                                    modifier = Modifier.fillMaxSize().padding(10.dp),
                                    verticalArrangement = Arrangement.SpaceBetween,
                                ) {
                                    DsPill(platformGlyph(g.platform.key, g.platform.displayName), pillBg, pillFg)
                                    Text(
                                        text = g.bestTitle,
                                        fontFamily = ArkPixelFamily,
                                        fontSize = 13.sp,
                                        color = c.ink,
                                        maxLines = 4,
                                        overflow = TextOverflow.Ellipsis,
                                    )
                                    Text(g.extension, fontFamily = OpenMonoFamily, fontSize = 10.sp, color = c.muted)
                                }
                            }
                            if (isSelected) {
                                DsPill(
                                    text = "✓",
                                    bg = c.limeBg,
                                    fg = c.limeInk,
                                    modifier = Modifier.align(Alignment.TopStart).padding(6.dp),
                                )
                            } else if (isPinned) {
                                DsPill(
                                    text = "SYNC",
                                    bg = c.tealBg,
                                    fg = c.tealInk,
                                    modifier = Modifier.align(Alignment.TopStart).padding(6.dp),
                                )
                            }
                            if (g.modCount > 0) {
                                DsPill(
                                    text = "${g.modCount}m",
                                    bg = c.tealBg,
                                    fg = c.tealInk,
                                    modifier = Modifier.align(Alignment.TopEnd).padding(6.dp),
                                )
                            } else if (g.isMod) {
                                val (mBg, mFg) = modPillColors(g.modType, c)
                                DsPill(
                                    text = g.modType ?: "MOD",
                                    bg = mBg,
                                    fg = mFg,
                                    modifier = Modifier.align(Alignment.TopEnd).padding(6.dp),
                                )
                            }
                        }
                        Spacer(Modifier.height(8.dp))
                        Text(
                            text = g.bestTitle,
                            fontFamily = ArkPixelFamily,
                            fontSize = 12.sp,
                            color = c.ink,
                            maxLines = 2,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Text(
                            text = formatBytes(g.sizeBytes),
                            fontFamily = OpenMonoFamily,
                            fontSize = 10.sp,
                            color = c.muted,
                        )
                    }
                }
            }
        }
    }
}

@Composable
fun ModsScreen(
    mods: List<GameDto>,
    search: String,
    loading: Boolean,
    onSearchChange: (String) -> Unit,
    onOpenMod: (GameDto) -> Unit,
    onOpenGameId: (Long) -> Unit,
    onDownload: (GameDto) -> Unit,
) {
    val c = LocalKivotosColors.current
    Column(modifier = Modifier.fillMaxSize().background(c.bg)) {
        DsTopScreen {
            DsPill("ADD-ON CATALOG", c.violetBg, c.violetInk)
            Spacer(Modifier.height(6.dp))
            Text("Mods & ROM Hacks", fontFamily = ArkPixelFamily, fontSize = 20.sp, color = c.ink)
            Text("${mods.size} parches y mods indexados", fontFamily = OpenMonoFamily, fontSize = 12.sp, color = c.inkSoft)
        }

        DsHinge("Touch Deck · Patches & Hacks")

        OutlinedTextField(
            value = search,
            onValueChange = onSearchChange,
            modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 8.dp),
            singleLine = true,
            placeholder = { Text("Buscar mods, parches, traducciones…", fontFamily = OpenMonoFamily, fontSize = 12.sp) },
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

        if (loading) {
            Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                Text("Cargando mods…", fontFamily = OpenMonoFamily, color = c.muted)
            }
        } else {
            LazyColumn(
                contentPadding = PaddingValues(14.dp),
                verticalArrangement = Arrangement.spacedBy(10.dp),
            ) {
                items(mods, key = { it.id }) { m ->
                    val (mBg, mFg) = modPillColors(m.modType, c)
                    val (pBg, pFg) = platformPillColors(m.platform.key, c)
                    DsTile(modifier = Modifier.fillMaxWidth(), onClick = { onOpenMod(m) }) {
                        Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                            DsPill(m.modType ?: "MOD", mBg, mFg)
                            DsPill(platformGlyph(m.platform.key, m.platform.displayName), pBg, pFg)
                        }
                        Spacer(Modifier.height(6.dp))
                        Text(m.bestTitle, fontFamily = ArkPixelFamily, fontSize = 14.sp, color = c.ink)
                        Text(
                            "${m.fileName} · ${formatBytes(m.sizeBytes)}",
                            fontFamily = OpenMonoFamily,
                            fontSize = 11.sp,
                            color = c.muted,
                            maxLines = 1,
                            overflow = TextOverflow.Ellipsis,
                        )
                        Spacer(Modifier.height(8.dp))
                        Row(
                            modifier = Modifier.fillMaxWidth(),
                            horizontalArrangement = Arrangement.SpaceBetween,
                            verticalAlignment = Alignment.CenterVertically,
                        ) {
                            if (m.parentGame != null) {
                                DsKeyButton(
                                    text = "↳ ${m.parentGame.displayTitle}",
                                    onClick = { onOpenGameId(m.parentGame.id) },
                                )
                            } else {
                                Spacer(Modifier.width(1.dp))
                            }
                            DsKeyButton(text = "▶ Descargar", accent = true, onClick = { onDownload(m) })
                        }
                    }
                }
            }
        }
    }
}

@Composable
fun GameDetailScreen(
    game: GameDto?,
    loading: Boolean,
    downloadState: DownloadState?,
    safFolderSet: Boolean,
    pinnedForSync: Boolean,
    imageLoader: ImageLoader,
    mediaUrl: (String?) -> String?,
    onBack: () -> Unit,
    onDownload: (GameDto) -> Unit,
    onTogglePinForSync: (GameDto) -> Unit,
    onPickEmulatorFolder: (String) -> Unit,
    onOpenGameId: (Long) -> Unit,
) {
    val c = LocalKivotosColors.current

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.bg)
            .verticalScroll(rememberScrollState()),
    ) {
        if (loading || game == null) {
            DsTopScreen {
                DsKeyButton(text = "← Volver", onClick = onBack)
                Spacer(Modifier.height(12.dp))
                Text("Cargando cartucho…", fontFamily = OpenMonoFamily, color = c.muted)
            }
            return
        }

        val (pBg, pFg) = platformPillColors(game.platform.key, c)
        DsTopScreen {
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.SpaceBetween,
                verticalAlignment = Alignment.CenterVertically,
            ) {
                DsKeyButton(text = "← Volver", onClick = onBack)
                DsKeyButton(
                    text = if (safFolderSet) "Carpeta SAF ✓" else "Carpeta emulador",
                    onClick = { onPickEmulatorFolder(game.platform.key) },
                )
            }
            Spacer(Modifier.height(12.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(12.dp)) {
                Box(
                    modifier = Modifier
                        .width(104.dp)
                        .aspectRatio(2f / 3f)
                        .clip(RoundedCornerShape(10.dp))
                        .background(c.bandBg)
                        .border(1.dp, c.bezel, RoundedCornerShape(10.dp)),
                ) {
                    val cover = mediaUrl(game.metadata?.coverUrl)
                    if (cover != null) {
                        AsyncImage(
                            model = cover,
                            imageLoader = imageLoader,
                            contentDescription = game.bestTitle,
                            contentScale = ContentScale.Crop,
                            modifier = Modifier.fillMaxSize(),
                        )
                    } else {
                        Box(Modifier.fillMaxSize(), contentAlignment = Alignment.Center) {
                            DsPill(platformGlyph(game.platform.key, game.platform.displayName), pBg, pFg)
                        }
                    }
                }
                Column(modifier = Modifier.weight(1f)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                        DsPill(platformGlyph(game.platform.key, game.platform.displayName), pBg, pFg)
                        if (game.isMod) {
                            val (mBg, mFg) = modPillColors(game.modType, c)
                            DsPill(game.modType ?: "MOD", mBg, mFg)
                        } else if (!game.mods.isNullOrEmpty()) {
                            DsPill("${game.mods.size} mods", c.tealBg, c.tealInk)
                        }
                    }
                    Spacer(Modifier.height(6.dp))
                    Text(game.bestTitle, fontFamily = ArkPixelFamily, fontSize = 18.sp, color = c.ink)
                    Spacer(Modifier.height(4.dp))
                    Text(
                        "${game.platform.displayName} · ${formatBytes(game.sizeBytes)}",
                        fontFamily = OpenMonoFamily,
                        fontSize = 11.sp,
                        color = c.muted,
                    )
                    game.metadata?.developer?.let { dev ->
                        Text(dev, fontFamily = OpenMonoFamily, fontSize = 11.sp, color = c.inkSoft)
                    }
                    game.metadata?.releaseDate?.let { dt ->
                        Text(dt, fontFamily = OpenMonoFamily, fontSize = 11.sp, color = c.muted)
                    }
                }
            }

            game.metadata?.synopsis?.takeIf { it.isNotBlank() }?.let { syn ->
                Spacer(Modifier.height(10.dp))
                Text(syn, fontFamily = OpenMonoFamily, fontSize = 12.sp, color = c.inkSoft)
            }

            Spacer(Modifier.height(12.dp))
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                DsKeyButton(
                    text = "▶ Descargar (${formatBytes(game.sizeBytes)})",
                    accent = true,
                    modifier = Modifier.weight(1f),
                    onClick = { onDownload(game) },
                )
                DsKeyButton(
                    text = if (pinnedForSync) "★ Sync" else "☆ Sync",
                    primary = pinnedForSync,
                    onClick = { onTogglePinForSync(game) },
                )
            }

            if (downloadState != null && downloadState.gameId == game.id) {
                Spacer(Modifier.height(8.dp))
                if (downloadState.error != null) {
                    Text(downloadState.error, fontFamily = OpenMonoFamily, fontSize = 11.sp, color = c.dangerInk)
                } else if (downloadState.done) {
                    Text(
                        "Guardado en: ${downloadState.savedLocation}",
                        fontFamily = OpenMonoFamily,
                        fontSize = 11.sp,
                        color = c.ledGreen,
                    )
                } else {
                    LinearProgressIndicator(
                        progress = { downloadState.fraction },
                        modifier = Modifier.fillMaxWidth().height(6.dp).clip(RoundedCornerShape(99.dp)),
                        color = c.accentBlue,
                        trackColor = c.bandBg,
                    )
                    Spacer(Modifier.height(4.dp))
                    Text(
                        "${formatBytes(downloadState.bytesRead)} / ${formatBytes(downloadState.totalBytes)}",
                        fontFamily = OpenMonoFamily,
                        fontSize = 11.sp,
                        color = c.muted,
                    )
                }
            }
        }

        DsHinge(if (game.isMod) "Touch Deck · Base Game" else "Touch Deck · Available Mods")

        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (game.isMod && game.parentGame != null) {
                DsTile(
                    modifier = Modifier.fillMaxWidth(),
                    onClick = { onOpenGameId(game.parentGame.id) },
                ) {
                    DsPill("BASE GAME", c.limeBg, c.limeInk)
                    Spacer(Modifier.height(6.dp))
                    Text(game.parentGame.displayTitle, fontFamily = ArkPixelFamily, fontSize = 15.sp, color = c.ink)
                    Text(game.parentGame.fileName, fontFamily = OpenMonoFamily, fontSize = 11.sp, color = c.muted)
                }
            }

            if (!game.isMod) {
                val availMods = game.mods.orEmpty()
                DsTile(modifier = Modifier.fillMaxWidth()) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.SpaceBetween,
                        verticalAlignment = Alignment.CenterVertically,
                    ) {
                        Text(
                            text = "MODS DISPONIBLES (${availMods.size})",
                            fontFamily = OpenMonoCondFamily,
                            fontWeight = FontWeight.Bold,
                            fontSize = 11.sp,
                            color = c.muted,
                        )
                        if (availMods.isNotEmpty()) DsPill("ADD-ONS", c.tealBg, c.tealInk)
                    }
                    Spacer(Modifier.height(8.dp))
                    if (availMods.isEmpty()) {
                        Text(
                            "No hay mods enlazados a este videojuego todavía.",
                            fontFamily = OpenMonoFamily,
                            fontSize = 12.sp,
                            color = c.muted,
                        )
                    } else {
                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            for (m in availMods) {
                                val (mBg, mFg) = modPillColors(m.modType, c)
                                DsTile(
                                    modifier = Modifier.fillMaxWidth(),
                                    onClick = { onOpenGameId(m.id) },
                                ) {
                                    Row(
                                        modifier = Modifier.fillMaxWidth(),
                                        horizontalArrangement = Arrangement.SpaceBetween,
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        Column(modifier = Modifier.weight(1f)) {
                                            DsPill(m.modType ?: "MOD", mBg, mFg)
                                            Spacer(Modifier.height(4.dp))
                                            Text(m.bestTitle, fontFamily = ArkPixelFamily, fontSize = 13.sp, color = c.ink)
                                            Text(formatBytes(m.sizeBytes), fontFamily = OpenMonoFamily, fontSize = 11.sp, color = c.muted)
                                        }
                                        DsKeyButton(text = "▶ DL", accent = true, onClick = { onDownload(m) })
                                    }
                                }
                            }
                        }
                    }
                }
            }

            DsTile(modifier = Modifier.fillMaxWidth()) {
                Text("FILE SPEC", fontFamily = OpenMonoCondFamily, fontWeight = FontWeight.Bold, fontSize = 11.sp, color = c.muted)
                Spacer(Modifier.height(6.dp))
                Text("Archivo: ${game.fileName}", fontFamily = OpenMonoFamily, fontSize = 12.sp, color = c.ink)
                Text("Extensión: ${game.extension}", fontFamily = OpenMonoFamily, fontSize = 12.sp, color = c.inkSoft)
                Text("Tamaño: ${formatBytes(game.sizeBytes)}", fontFamily = OpenMonoFamily, fontSize = 12.sp, color = c.inkSoft)
            }
        }
    }
}
