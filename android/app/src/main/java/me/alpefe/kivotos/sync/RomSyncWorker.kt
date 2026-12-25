package me.alpefe.kivotos.sync

import android.content.Context
import androidx.work.Constraints
import androidx.work.CoroutineWorker
import androidx.work.ExistingPeriodicWorkPolicy
import androidx.work.NetworkType
import androidx.work.PeriodicWorkRequestBuilder
import androidx.work.WorkManager
import androidx.work.WorkerParameters
import me.alpefe.kivotos.data.RouteKind
import me.alpefe.kivotos.data.SyncConfig
import me.alpefe.kivotos.data.SyncPhase
import me.alpefe.kivotos.data.VaultStore
import me.alpefe.kivotos.network.KivotosApiClient
import java.util.concurrent.TimeUnit

/**
 * Optional periodic background worker for Server -> Mobile ROM synchronization.
 * Only scheduled when the user explicitly enables both Sync and Auto-Background Sync.
 */
class RomSyncWorker(
    appContext: Context,
    params: WorkerParameters,
) : CoroutineWorker(appContext, params) {

    override suspend fun doWork(): Result {
        val store = VaultStore(applicationContext)
        val config = store.loadSyncConfig()
        if (!config.enabled || !config.autoBackground || !config.hasAnySelection()) {
            return Result.success()
        }

        val profile = store.loadProfile()
        if (!profile.hasAnyEndpoint()) {
            return Result.success()
        }

        val api = KivotosApiClient(applicationContext)
        val endpoint = api.resolveBestEndpoint(profile) ?: return Result.retry()
        if (config.lanOnly && endpoint.kind != RouteKind.LAN) {
            return Result.success()
        }
        api.configure(profile, endpoint.baseUrl)

        val engine = RomSyncEngine(applicationContext, store, api)
        val outcome = engine.syncConfig(config)
        return if (outcome.phase == SyncPhase.ERROR && outcome.completedFiles == 0) {
            Result.retry()
        } else {
            Result.success()
        }
    }
}

object SyncScheduler {
    private const val UNIQUE_WORK_NAME = "kivotos_rom_sync_periodic"

    /** Apply or cancel the periodic WorkManager job according to [config]. */
    fun apply(context: Context, config: SyncConfig) {
        val wm = WorkManager.getInstance(context)
        if (!config.enabled || !config.autoBackground || !config.hasAnySelection()) {
            wm.cancelUniqueWork(UNIQUE_WORK_NAME)
            return
        }

        val constraints = Constraints.Builder()
            .setRequiredNetworkType(if (config.wifiOnly) NetworkType.UNMETERED else NetworkType.CONNECTED)
            .build()

        val hours = config.intervalHours.coerceIn(1, 168).toLong()
        val request = PeriodicWorkRequestBuilder<RomSyncWorker>(hours, TimeUnit.HOURS)
            .setConstraints(constraints)
            .build()

        wm.enqueueUniquePeriodicWork(
            UNIQUE_WORK_NAME,
            ExistingPeriodicWorkPolicy.UPDATE,
            request,
        )
    }
}
