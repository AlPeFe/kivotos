package me.alpefe.kivotos.data

import android.content.Context
import kotlinx.serialization.encodeToString
import kotlinx.serialization.json.Json

class VaultStore(context: Context) {
    private val prefs = context.getSharedPreferences("kivotos_vault", Context.MODE_PRIVATE)
    private val json = Json { ignoreUnknownKeys = true }

    fun loadProfile(): VaultProfile {
        val raw = prefs.getString(KEY_PROFILE, null) ?: return VaultProfile()
        return runCatching { json.decodeFromString<VaultProfile>(raw) }.getOrElse { VaultProfile() }
    }

    fun saveProfile(profile: VaultProfile) {
        prefs.edit().putString(KEY_PROFILE, json.encodeToString(profile)).apply()
    }

    fun loadTheme(): ThemeMode {
        val raw = prefs.getString(KEY_THEME, ThemeMode.AUTO.name)
        return runCatching { ThemeMode.valueOf(raw ?: ThemeMode.AUTO.name) }.getOrElse { ThemeMode.AUTO }
    }

    fun saveTheme(mode: ThemeMode) {
        prefs.edit().putString(KEY_THEME, mode.name).apply()
    }

    /** Persisted SAF tree URI for a platform's emulator ROM folder. */
    fun getPlatformFolderUri(platformKey: String): String? =
        prefs.getString("$KEY_FOLDER_PREFIX$platformKey", null)

    fun setPlatformFolderUri(platformKey: String, uri: String?) {
        val ed = prefs.edit()
        if (uri.isNullOrBlank()) ed.remove("$KEY_FOLDER_PREFIX$platformKey")
        else ed.putString("$KEY_FOLDER_PREFIX$platformKey", uri)
        ed.apply()
    }

    companion object {
        private const val KEY_PROFILE = "vault_profile"
        private const val KEY_THEME = "theme_mode"
        private const val KEY_FOLDER_PREFIX = "saf_folder_"
    }
}
