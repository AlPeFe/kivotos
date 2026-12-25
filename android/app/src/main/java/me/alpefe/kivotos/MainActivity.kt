package me.alpefe.kivotos

import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.Job
import kotlinx.coroutines.launch
import me.alpefe.kivotos.data.ActiveEndpoint
import me.alpefe.kivotos.data.DownloadState
import me.alpefe.kivotos.data.GameDto
import me.alpefe.kivotos.data.MetadataStatsDto
import me.alpefe.kivotos.data.PinnedSyncRom
import me.alpefe.kivotos.data.PlatformDto
import me.alpefe.kivotos.data.SyncConfig
import me.alpefe.kivotos.data.SyncFolderDto
import me.alpefe.kivotos.data.SyncPhase
import me.alpefe.kivotos.data.SyncPlan
import me.alpefe.kivotos.data.SyncRunState
import me.alpefe.kivotos.data.ThemeMode
import me.alpefe.kivotos.data.VaultProfile
import me.alpefe.kivotos.data.parseConnectUri
import me.alpefe.kivotos.data.VaultStore
import me.alpefe.kivotos.network.AuthRequiredException
import me.alpefe.kivotos.network.KivotosApiClient
import me.alpefe.kivotos.network.LanDiscoveryManager
import me.alpefe.kivotos.sync.RomSyncEngine
import me.alpefe.kivotos.sync.SyncScheduler
import me.alpefe.kivotos.ui.components.DsBottomDock
import me.alpefe.kivotos.ui.components.DsTopBar
import me.alpefe.kivotos.ui.screens.ConnectScreen
import me.alpefe.kivotos.ui.screens.GameDetailScreen
import me.alpefe.kivotos.ui.screens.HomeScreen
import me.alpefe.kivotos.ui.screens.ModsScreen
import me.alpefe.kivotos.ui.screens.PlatformScreen
import me.alpefe.kivotos.ui.screens.SyncScreen
import me.alpefe.kivotos.ui.theme.KivotosTheme

sealed interface ScreenRoute {
    data object Connect : ScreenRoute
    data object Home : ScreenRoute
    data class Platform(val platform: PlatformDto) : ScreenRoute
    data object Mods : ScreenRoute
    data object Sync : ScreenRoute
    data class GameDetail(val gameId: Long, val back: ScreenRoute) : ScreenRoute
}

class MainActivity : ComponentActivity() {

    private lateinit var store: VaultStore
    private lateinit var api: KivotosApiClient
    private lateinit var discovery: LanDiscoveryManager

    private val pendingDeepLink = mutableStateOf<String?>(null)
    private var pendingSafPlatformKey: String? = null
    private val safVersion = mutableStateOf(0)

    private val lanPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { /* discovery retries cleanly */ }

    private val safFolderLauncher = registerForActivityResult(
        ActivityResultContracts.OpenDocumentTree(),
    ) { uri: Uri? ->
        val key = pendingSafPlatformKey
        if (uri != null && key != null) {
            val flags = Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
            runCatching { contentResolver.takePersistableUriPermission(uri, flags) }
            if (key == SYNC_ROOT_SAF_KEY) {
                store.setSyncRootFolderUri(uri.toString())
            } else {
                store.setPlatformFolderUri(key, uri.toString())
            }
            safVersion.value++
        }
        pendingSafPlatformKey = null
    }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        store = VaultStore(this)
        api = KivotosApiClient(this)
        discovery = LanDiscoveryManager(this)
        SyncScheduler.apply(this, store.loadSyncConfig())

        if (Build.VERSION.SDK_INT >= 37) {
            lanPermissionLauncher.launch("android.permission.ACCESS_LOCAL_NETWORK")
        }

        handleDeepLink(intent)

        setContent {
            KivotosAndroidRoot(
                store = store,
                api = api,
                discovery = discovery,
                deepLink = pendingDeepLink.value,
                safTick = safVersion.value,
                onConsumeDeepLink = { pendingDeepLink.value = null },
                onPickSafFolder = { platformKey ->
                    pendingSafPlatformKey = platformKey
                    safFolderLauncher.launch(null)
                },
                onPickSyncRootFolder = {
                    pendingSafPlatformKey = SYNC_ROOT_SAF_KEY
                    safFolderLauncher.launch(null)
                },
                onClearSyncRootFolder = {
                    store.setSyncRootFolderUri(null)
                    safVersion.value++
                },
            )
        }
    }

    companion object {
        private const val SYNC_ROOT_SAF_KEY = "__sync_root__"
    }

    override fun onNewIntent(intent: Intent) {
        super.onNewIntent(intent)
        handleDeepLink(intent)
    }

    override fun onDestroy() {
        discovery.stop()
        super.onDestroy()
    }

    private fun handleDeepLink(intent: Intent?) {
        val data = intent?.dataString ?: return
        if (data.startsWith("kivotos://connect")) {
            pendingDeepLink.value = data
        }
    }
}

@Composable
private fun KivotosAndroidRoot(
    store: VaultStore,
    api: KivotosApiClient,
    discovery: LanDiscoveryManager,
    deepLink: String?,
    safTick: Int,
    onConsumeDeepLink: () -> Unit,
    onPickSafFolder: (String) -> Unit,
    onPickSyncRootFolder: () -> Unit,
    onClearSyncRootFolder: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val syncEngine = remember(context, store, api) { RomSyncEngine(context, store, api) }
    var themeMode by remember { mutableStateOf(store.loadTheme()) }
    var profile by remember { mutableStateOf(store.loadProfile()) }
    var activeEndpoint by remember { mutableStateOf<ActiveEndpoint?>(null) }
    var route by remember {
        mutableStateOf<ScreenRoute>(if (profile.hasAnyEndpoint()) ScreenRoute.Home else ScreenRoute.Connect)
    }

    // Optional Server -> Mobile ROM Sync state
    var syncConfig by remember { mutableStateOf(store.loadSyncConfig()) }
    var syncFolders by remember { mutableStateOf<List<SyncFolderDto>>(emptyList()) }
    var loadingSyncFolders by remember { mutableStateOf(false) }
    var syncPlan by remember { mutableStateOf<SyncPlan?>(null) }
    var checkingSyncPlan by remember { mutableStateOf(false) }
    var syncRunState by remember { mutableStateOf(SyncRunState()) }
    var syncJob by remember { mutableStateOf<Job?>(null) }

    // Manual ROM multi-selection on PlatformScreen
    var selectionMode by remember { mutableStateOf(false) }
    var selectedPlatformGames by remember { mutableStateOf<Map<Long, GameDto>>(emptyMap()) }

    val discovered by discovery.servers.collectAsState()
    val scanning by discovery.scanning.collectAsState()

    var connecting by remember { mutableStateOf(false) }
    var connectStatus by remember { mutableStateOf<String?>(null) }
    var connectError by remember { mutableStateOf<String?>(null) }

    // Library state
    var platforms by remember { mutableStateOf<List<PlatformDto>>(emptyList()) }
    var stats by remember { mutableStateOf<MetadataStatsDto?>(null) }
    var loadingHome by remember { mutableStateOf(false) }
    var homeError by remember { mutableStateOf<String?>(null) }

    var platformGames by remember { mutableStateOf<List<GameDto>>(emptyList()) }
    var platformSearch by remember { mutableStateOf("") }
    var platformKind by remember { mutableStateOf("game") }
    var loadingPlatform by remember { mutableStateOf(false) }

    var modsList by remember { mutableStateOf<List<GameDto>>(emptyList()) }
    var modsSearch by remember { mutableStateOf("") }
    var loadingMods by remember { mutableStateOf(false) }

    var detailGame by remember { mutableStateOf<GameDto?>(null) }
    var loadingDetail by remember { mutableStateOf(false) }
    var downloadState by remember { mutableStateOf<DownloadState?>(null) }

    fun loadHomeData() {
        scope.launch {
            loadingHome = true
            homeError = null
            try {
                platforms = api.platforms()
                stats = runCatching { api.metadataStats() }.getOrNull()
            } catch (_: AuthRequiredException) {
                connectError = "Este vault requiere contraseña de acceso."
                route = ScreenRoute.Connect
            } catch (e: Exception) {
                homeError = e.message ?: "Error de conexión"
            } finally {
                loadingHome = false
            }
        }
    }

    fun connectWithProfile(nextProfile: VaultProfile, password: String) {
        scope.launch {
            connecting = true
            connectError = null
            connectStatus = "Probando LAN → Tailscale → DNS…"
            try {
                val resolved = api.resolveBestEndpoint(nextProfile)
                if (resolved == null) {
                    connectError = "No se pudo contactar con ningún endpoint (LAN / Tailscale / DNS)."
                    connectStatus = null
                    return@launch
                }

                var updated = nextProfile.copy(
                    vaultId = resolved.info.vaultId.ifBlank { nextProfile.vaultId },
                    name = resolved.info.name.ifBlank { nextProfile.name },
                    tailscaleUrl = nextProfile.tailscaleUrl.ifBlank { resolved.info.tailscaleUrl.orEmpty() },
                    publicUrl = nextProfile.publicUrl.ifBlank { resolved.info.publicUrl.orEmpty() },
                    authRequired = resolved.info.authRequired,
                )

                if (password.isNotBlank()) {
                    val login = api.login(resolved.baseUrl, password)
                    updated = updated.copy(bearerToken = login.token)
                }

                api.configure(updated, resolved.baseUrl)
                store.saveProfile(updated)
                profile = updated
                activeEndpoint = resolved
                connectStatus = "Conectado vía ${resolved.kind.label} (${resolved.baseUrl})"
                route = ScreenRoute.Home
                loadHomeData()
            } catch (e: Exception) {
                connectError = e.message ?: "Error al conectar"
                connectStatus = null
            } finally {
                connecting = false
            }
        }
    }

    fun loadPlatformData(p: PlatformDto, kind: String, q: String) {
        scope.launch {
            loadingPlatform = true
            try {
                platformGames = api.games(platform = p.key, kind = kind, q = q.takeIf { it.isNotBlank() }).items
            } catch (_: AuthRequiredException) {
                route = ScreenRoute.Connect
            } catch (_: Exception) {
                platformGames = emptyList()
            } finally {
                loadingPlatform = false
            }
        }
    }

    fun loadModsData(q: String) {
        scope.launch {
            loadingMods = true
            try {
                modsList = api.mods(q = q.takeIf { it.isNotBlank() }).items
            } catch (_: AuthRequiredException) {
                route = ScreenRoute.Connect
            } catch (_: Exception) {
                modsList = emptyList()
            } finally {
                loadingMods = false
            }
        }
    }

    fun openGameDetail(gameId: Long, back: ScreenRoute) {
        route = ScreenRoute.GameDetail(gameId, back)
        scope.launch {
            loadingDetail = true
            detailGame = null
            try {
                detailGame = api.gameDetail(gameId)
            } catch (_: Exception) {
                detailGame = null
            } finally {
                loadingDetail = false
            }
        }
    }

    fun startDownload(game: GameDto) {
        scope.launch {
            val safUri = store.getPlatformFolderUri(game.platform.key)
            api.downloadGame(game, safUri) { st -> downloadState = st }
        }
    }

    fun updateSyncConfig(next: SyncConfig, recheckPlan: Boolean = true) {
        syncConfig = next
        store.saveSyncConfig(next)
        SyncScheduler.apply(context, next)
        if (!next.enabled) {
            syncPlan = null
            return
        }
        if (recheckPlan && activeEndpoint != null && next.hasAnySelection()) {
            scope.launch {
                checkingSyncPlan = true
                try {
                    syncPlan = syncEngine.planFromConfig(next)
                } catch (_: Exception) {
                    syncPlan = null
                } finally {
                    checkingSyncPlan = false
                }
            }
        } else if (!next.hasAnySelection()) {
            syncPlan = SyncPlan(0, 0, emptyList(), 0L)
        }
    }

    fun loadSyncFoldersAndPlan() {
        scope.launch {
            loadingSyncFolders = true
            checkingSyncPlan = true
            try {
                if (platforms.isEmpty()) {
                    platforms = runCatching { api.platforms() }.getOrDefault(platforms)
                }
                syncFolders = api.syncFolders()
                if (syncConfig.enabled && syncConfig.hasAnySelection()) {
                    syncPlan = syncEngine.planFromConfig(syncConfig)
                } else {
                    syncPlan = SyncPlan(0, 0, emptyList(), 0L)
                }
            } catch (_: AuthRequiredException) {
                route = ScreenRoute.Connect
            } catch (_: Exception) {
                // Keep previous state on transient network error
            } finally {
                loadingSyncFolders = false
                checkingSyncPlan = false
            }
        }
    }

    fun startConfiguredSync() {
        if (syncJob?.isActive == true) return
        val cfg = syncConfig
        syncJob = scope.launch {
            try {
                syncEngine.syncConfig(cfg) { st -> syncRunState = st }
                syncConfig = store.loadSyncConfig()
                if (syncConfig.enabled && syncConfig.hasAnySelection()) {
                    syncPlan = runCatching { syncEngine.planFromConfig(syncConfig) }.getOrNull()
                }
            } catch (_: CancellationException) {
                syncRunState = SyncRunState(
                    phase = SyncPhase.DONE,
                    message = "Sincronización cancelada.",
                )
            }
        }
    }

    fun startManualGamesSync(games: List<GameDto>) {
        if (games.isEmpty() || syncJob?.isActive == true) return
        syncJob = scope.launch {
            try {
                syncEngine.syncGames(games) { st -> syncRunState = st }
                syncConfig = store.loadSyncConfig()
            } catch (_: CancellationException) {
                syncRunState = SyncRunState(
                    phase = SyncPhase.DONE,
                    message = "Sincronización cancelada.",
                )
            }
        }
    }

    fun cancelActiveSync() {
        syncJob?.cancel()
        syncJob = null
    }

    fun togglePinRomForSync(game: GameDto) {
        val exists = syncConfig.pinnedRoms.any { it.id == game.id }
        val nextPinned = if (exists) {
            syncConfig.pinnedRoms.filterNot { it.id == game.id }
        } else {
            syncConfig.pinnedRoms + PinnedSyncRom(
                id = game.id,
                title = game.bestTitle,
                fileName = game.fileName,
                platformKey = game.platform.key,
                sizeBytes = game.sizeBytes,
            )
        }
        val nextCfg = syncConfig.copy(
            enabled = if (!exists) true else syncConfig.enabled,
            pinnedRoms = nextPinned,
        )
        updateSyncConfig(nextCfg, recheckPlan = route is ScreenRoute.Sync)
    }

    fun addGamesToSyncList(games: List<GameDto>) {
        if (games.isEmpty()) return
        val existingIds = syncConfig.selectedGameIds
        val additions = games
            .filter { it.id !in existingIds }
            .map { g ->
                PinnedSyncRom(
                    id = g.id,
                    title = g.bestTitle,
                    fileName = g.fileName,
                    platformKey = g.platform.key,
                    sizeBytes = g.sizeBytes,
                )
            }
        val nextCfg = syncConfig.copy(
            enabled = true,
            pinnedRoms = syncConfig.pinnedRoms + additions,
        )
        updateSyncConfig(nextCfg, recheckPlan = false)
        syncRunState = SyncRunState(
            phase = SyncPhase.DONE,
            message = if (additions.isEmpty()) "Esas ROMs ya estaban en la lista de Sync."
            else "${additions.size} ROM(s) añadidas a la lista de Sync.",
        )
    }

    // Boot: start LAN discovery + auto-connect saved multi-endpoint profile.
    LaunchedEffect(Unit) {
        discovery.start(scope)
        if (profile.hasAnyEndpoint()) {
            connectWithProfile(profile, "")
        }
    }

    // Handle kivotos://connect deep links.
    LaunchedEffect(deepLink) {
        if (!deepLink.isNullOrBlank()) {
            val parsed = parseConnectUri(deepLink, profile)
            onConsumeDeepLink()
            if (parsed != null) {
                connectWithProfile(parsed, "")
            }
        }
    }

    // Recompute sync plan if the user changed a SAF folder while viewing SyncScreen.
    LaunchedEffect(safTick) {
        if (safTick > 0 && route is ScreenRoute.Sync && activeEndpoint != null && syncConfig.enabled) {
            loadSyncFoldersAndPlan()
        }
    }

    KivotosTheme(themeMode = themeMode) {
        Column(modifier = Modifier.fillMaxSize()) {
            DsTopBar(
                routeKind = activeEndpoint?.kind,
                vaultName = activeEndpoint?.info?.name ?: profile.name.ifBlank { "kivotos" },
                themeMode = themeMode,
                onBrandClick = { if (activeEndpoint != null) route = ScreenRoute.Home else route = ScreenRoute.Connect },
                onRouteClick = { route = ScreenRoute.Connect },
                onCycleTheme = {
                    val order = ThemeMode.entries
                    val next = order[(order.indexOf(themeMode) + 1) % order.size]
                    themeMode = next
                    store.saveTheme(next)
                },
            )

            Box(modifier = Modifier.weight(1f)) {
                when (val r = route) {
                    is ScreenRoute.Connect -> ConnectScreen(
                        profile = profile,
                        activeEndpoint = activeEndpoint,
                        discovered = discovered,
                        scanning = scanning,
                        connecting = connecting,
                        statusMessage = connectStatus,
                        errorMessage = connectError,
                        onRescanLan = { discovery.start(scope) },
                        onPickDiscovered = { srv ->
                            val next = profile.copy(
                                vaultId = srv.vaultId.ifBlank { profile.vaultId },
                                name = srv.name,
                                lanUrl = srv.url,
                                authRequired = srv.authRequired,
                            )
                            profile = next
                            if (!srv.authRequired) connectWithProfile(next, "")
                        },
                        onSaveAndConnect = { next, pw -> connectWithProfile(next, pw) },
                    )

                    is ScreenRoute.Home -> HomeScreen(
                        platforms = platforms,
                        stats = stats,
                        loading = loadingHome,
                        error = homeError,
                        onOpenPlatform = { p ->
                            platformSearch = ""
                            platformKind = "game"
                            selectionMode = false
                            selectedPlatformGames = emptyMap()
                            route = ScreenRoute.Platform(p)
                            loadPlatformData(p, "game", "")
                        },
                        onOpenMods = {
                            modsSearch = ""
                            route = ScreenRoute.Mods
                            loadModsData("")
                        },
                        onRefresh = { loadHomeData() },
                    )

                    is ScreenRoute.Platform -> {
                        val _tick = safTick
                        val hasSaf = store.getPlatformFolderUri(r.platform.key) != null
                        PlatformScreen(
                            platform = r.platform,
                            games = platformGames,
                            search = platformSearch,
                            kindFilter = platformKind,
                            safFolderSet = hasSaf,
                            loading = loadingPlatform,
                            selectionMode = selectionMode,
                            selectedGameIds = selectedPlatformGames.keys,
                            pinnedSyncIds = syncConfig.selectedGameIds,
                            syncRunState = syncRunState,
                            imageLoader = api.imageLoader,
                            mediaUrl = api::mediaUrl,
                            onBack = {
                                selectionMode = false
                                selectedPlatformGames = emptyMap()
                                route = ScreenRoute.Home
                            },
                            onSearchChange = { q ->
                                platformSearch = q
                                loadPlatformData(r.platform, platformKind, q)
                            },
                            onKindChange = { k ->
                                platformKind = k
                                loadPlatformData(r.platform, k, platformSearch)
                            },
                            onPickEmulatorFolder = { onPickSafFolder(r.platform.key) },
                            onToggleSelectionMode = {
                                selectionMode = !selectionMode
                                if (!selectionMode) selectedPlatformGames = emptyMap()
                            },
                            onToggleSelectGame = { g ->
                                val next = selectedPlatformGames.toMutableMap()
                                if (g.id in next) next.remove(g.id) else next[g.id] = g
                                selectedPlatformGames = next
                            },
                            onSelectAllVisible = {
                                val next = selectedPlatformGames.toMutableMap()
                                for (g in platformGames) next[g.id] = g
                                selectedPlatformGames = next
                            },
                            onClearSelection = { selectedPlatformGames = emptyMap() },
                            onSyncSelectedNow = {
                                startManualGamesSync(selectedPlatformGames.values.toList())
                            },
                            onAddSelectedToSyncList = {
                                addGamesToSyncList(selectedPlatformGames.values.toList())
                                selectionMode = false
                                selectedPlatformGames = emptyMap()
                            },
                            onCancelSync = { cancelActiveSync() },
                            onOpenGame = { g -> openGameDetail(g.id, r) },
                        )
                    }

                    is ScreenRoute.Sync -> {
                        val _tick = safTick
                        SyncScreen(
                            config = syncConfig,
                            platforms = platforms,
                            folders = syncFolders,
                            loadingFolders = loadingSyncFolders,
                            plan = syncPlan,
                            checkingPlan = checkingSyncPlan,
                            runState = syncRunState,
                            syncRootFolderSet = store.getSyncRootFolderUri() != null,
                            hasPlatformSaf = { key -> store.getPlatformFolderUri(key) != null },
                            onUpdateConfig = { next -> updateSyncConfig(next) },
                            onPickSyncRootFolder = onPickSyncRootFolder,
                            onClearSyncRootFolder = {
                                onClearSyncRootFolder()
                                if (syncConfig.enabled) loadSyncFoldersAndPlan()
                            },
                            onPickPlatformFolder = { key -> onPickSafFolder(key) },
                            onRefreshFoldersAndPlan = { loadSyncFoldersAndPlan() },
                            onStartSync = { startConfiguredSync() },
                            onCancelSync = { cancelActiveSync() },
                            onBrowsePlatforms = {
                                route = ScreenRoute.Home
                                if (platforms.isEmpty()) loadHomeData()
                            },
                        )
                    }

                    is ScreenRoute.Mods -> ModsScreen(
                        mods = modsList,
                        search = modsSearch,
                        loading = loadingMods,
                        onSearchChange = { q ->
                            modsSearch = q
                            loadModsData(q)
                        },
                        onOpenMod = { m -> openGameDetail(m.id, ScreenRoute.Mods) },
                        onOpenGameId = { id -> openGameDetail(id, ScreenRoute.Mods) },
                        onDownload = { m -> startDownload(m) },
                    )

                    is ScreenRoute.GameDetail -> {
                        val _tick = safTick
                        val hasSaf = detailGame?.let { store.getPlatformFolderUri(it.platform.key) != null } ?: false
                        val isPinned = detailGame?.let { it.id in syncConfig.selectedGameIds } ?: false
                        GameDetailScreen(
                            game = detailGame,
                            loading = loadingDetail,
                            downloadState = downloadState,
                            safFolderSet = hasSaf,
                            pinnedForSync = isPinned,
                            imageLoader = api.imageLoader,
                            mediaUrl = api::mediaUrl,
                            onBack = { route = r.back },
                            onDownload = { g -> startDownload(g) },
                            onTogglePinForSync = { g -> togglePinRomForSync(g) },
                            onPickEmulatorFolder = { key -> onPickSafFolder(key) },
                            onOpenGameId = { id -> openGameDetail(id, r.back) },
                        )
                    }
                }
            }

            val dockActive = when (route) {
                is ScreenRoute.Connect -> "connect"
                is ScreenRoute.Mods -> "mods"
                is ScreenRoute.Sync -> "sync"
                else -> "home"
            }
            DsBottomDock(
                activeTab = dockActive,
                onSelect = { tab ->
                    when (tab) {
                        "home" -> if (activeEndpoint != null) {
                            route = ScreenRoute.Home
                            if (platforms.isEmpty()) loadHomeData()
                        } else {
                            route = ScreenRoute.Connect
                        }
                        "mods" -> if (activeEndpoint != null) {
                            route = ScreenRoute.Mods
                            loadModsData(modsSearch)
                        } else {
                            route = ScreenRoute.Connect
                        }
                        "sync" -> if (activeEndpoint != null) {
                            route = ScreenRoute.Sync
                            loadSyncFoldersAndPlan()
                        } else {
                            route = ScreenRoute.Connect
                        }
                        "connect" -> route = ScreenRoute.Connect
                    }
                },
            )
        }
    }
}
