package me.alpefe.kivotos.ui.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import me.alpefe.kivotos.R
import me.alpefe.kivotos.data.ThemeMode

val ArkPixelFamily = FontFamily(
    Font(R.font.ark_pixel_12px, FontWeight.Normal),
    Font(R.font.ark_pixel_12px, FontWeight.Bold),
)

val OpenMonoFamily = FontFamily(
    Font(R.font.open_mono_regular, FontWeight.Normal),
    Font(R.font.open_mono_bold, FontWeight.Bold),
)

val OpenMonoCondFamily = FontFamily(
    Font(R.font.open_mono_condensed_bold, FontWeight.Bold),
)

@Immutable
data class KivotosColors(
    val isDark: Boolean,
    val bg: Color,
    val bandBg: Color,
    val surface: Color,
    val screenBg: Color,
    val tileBg: Color,
    val ink: Color,
    val inkSoft: Color,
    val muted: Color,
    val bezel: Color,
    val bezelHi: Color,
    val keyShadow: Color,
    val accentBlue: Color,
    val ledGreen: Color,
    val coralBg: Color = Color(0xFFF58A6C),
    val coralInk: Color = Color(0xFF1C0F0C),
    val amberBg: Color = Color(0xFFF4D35E),
    val amberInk: Color = Color(0xFF1C190C),
    val limeBg: Color = Color(0xFFA3E67A),
    val limeInk: Color = Color(0xFF111F0A),
    val skyBg: Color = Color(0xFF8CC8FF),
    val skyInk: Color = Color(0xFF0B1929),
    val tealBg: Color = Color(0xFF7EE0C6),
    val tealInk: Color = Color(0xFF0A1F1A),
    val violetBg: Color = Color(0xFFC6B5FF),
    val violetInk: Color = Color(0xFF171029),
    val pillInkBg: Color,
    val pillInkFg: Color,
    val dangerInk: Color,
)

/** Putty Stone light palette (BRAND.md §4) */
val LightKivotosColors = KivotosColors(
    isDark = false,
    bg = Color(0xFFD9DAD3),
    bandBg = Color(0xFFD3D4CD),
    surface = Color(0xFFF4F4EF),
    screenBg = Color(0xFFE7E8E2),
    tileBg = Color(0xFFF6F6F2),
    ink = Color(0xFF1E1F1C),
    inkSoft = Color(0xFF43453F),
    muted = Color(0xFF676962),
    bezel = Color(0x291C1D1A),
    bezelHi = Color(0xD9FFFFFF),
    keyShadow = Color(0xFFB5B7AE),
    accentBlue = Color(0xFF2B7DE9),
    ledGreen = Color(0xFF2AA36B),
    pillInkBg = Color(0xFF262823),
    pillInkFg = Color(0xFFF4F5F0),
    dangerInk = Color(0xFF9C2B23),
)

/** Anodized Charcoal dark palette (BRAND.md §2 & §4) */
val DarkKivotosColors = KivotosColors(
    isDark = true,
    bg = Color(0xFF161715),
    bandBg = Color(0xFF111210),
    surface = Color(0xFF20221E),
    screenBg = Color(0xFF1A1C19),
    tileBg = Color(0xFF1D1F1C),
    ink = Color(0xFFE8E9E3),
    inkSoft = Color(0xFFB6B8B0),
    muted = Color(0xFF82857C),
    bezel = Color(0x26EBECE6),
    bezelHi = Color(0x12FFFFFF),
    keyShadow = Color(0xFF0A0B09),
    accentBlue = Color(0xFF5AA2FF),
    ledGreen = Color(0xFF49D18E),
    pillInkBg = Color(0xFFE8E9E3),
    pillInkFg = Color(0xFF141513),
    dangerInk = Color(0xFFF58A6C),
)

val LocalKivotosColors = staticCompositionLocalOf { LightKivotosColors }

@Composable
fun KivotosTheme(
    themeMode: ThemeMode = ThemeMode.AUTO,
    content: @Composable () -> Unit,
) {
    val dark = when (themeMode) {
        ThemeMode.AUTO -> isSystemInDarkTheme()
        ThemeMode.LIGHT -> false
        ThemeMode.DARK -> true
    }
    val colors = if (dark) DarkKivotosColors else LightKivotosColors
    val m3Scheme = if (dark) {
        darkColorScheme(
            primary = colors.accentBlue,
            secondary = colors.coralBg,
            background = colors.bg,
            surface = colors.tileBg,
            onPrimary = Color(0xFF0B1929),
            onBackground = colors.ink,
            onSurface = colors.ink,
        )
    } else {
        lightColorScheme(
            primary = colors.accentBlue,
            secondary = colors.coralBg,
            background = colors.bg,
            surface = colors.tileBg,
            onPrimary = Color(0xFFF6F6F2),
            onBackground = colors.ink,
            onSurface = colors.ink,
        )
    }

    CompositionLocalProvider(LocalKivotosColors provides colors) {
        MaterialTheme(
            colorScheme = m3Scheme,
            content = content,
        )
    }
}

fun platformPillColors(key: String, c: KivotosColors): Pair<Color, Color> = when {
    key == "pokemon" -> c.coralBg to c.coralInk
    key == "mods" -> c.violetBg to c.violetInk
    key.startsWith("nintendo-game-boy") -> c.amberBg to c.amberInk
    key.startsWith("nintendo-ds") || key.startsWith("nintendo-3ds") -> c.skyBg to c.skyInk
    key.startsWith("nintendo-") -> c.coralBg to c.coralInk
    key.startsWith("sony-") -> c.tealBg to c.tealInk
    key.startsWith("sega-") -> c.limeBg to c.limeInk
    else -> c.pillInkBg to c.pillInkFg
}

fun modPillColors(modType: String?, c: KivotosColors): Pair<Color, Color> = when (modType?.lowercase()) {
    "patch" -> c.tealBg to c.tealInk
    "romhack" -> c.violetBg to c.violetInk
    "translation" -> c.amberBg to c.amberInk
    else -> c.skyBg to c.skyInk
}
