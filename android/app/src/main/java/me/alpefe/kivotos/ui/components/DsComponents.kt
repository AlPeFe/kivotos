package me.alpefe.kivotos.ui.components

import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBarsPadding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import me.alpefe.kivotos.data.RouteKind
import me.alpefe.kivotos.data.ThemeMode
import me.alpefe.kivotos.ui.theme.ArkPixelFamily
import me.alpefe.kivotos.ui.theme.LocalKivotosColors
import me.alpefe.kivotos.ui.theme.OpenMonoCondFamily
import me.alpefe.kivotos.ui.theme.OpenMonoFamily

/** 3DS Top System Status Bar with coral brand mark, green LED, active route pill, and theme cycle. */
@Composable
fun DsTopBar(
    routeKind: RouteKind?,
    vaultName: String,
    themeMode: ThemeMode,
    onBrandClick: () -> Unit,
    onRouteClick: () -> Unit,
    onCycleTheme: () -> Unit,
) {
    val c = LocalKivotosColors.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(c.bandBg)
            .statusBarsPadding()
            .drawBehind {
                drawLine(
                    color = c.bezel,
                    start = Offset(0f, size.height),
                    end = Offset(size.width, size.height),
                    strokeWidth = 2f,
                )
            }
            .padding(horizontal = 14.dp, vertical = 10.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Row(
            modifier = Modifier
                .clip(RoundedCornerShape(8.dp))
                .clickable(onClick = onBrandClick)
                .padding(end = 6.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(28.dp)
                    .clip(RoundedCornerShape(7.dp))
                    .background(c.coralBg)
                    .border(1.dp, c.bezel, RoundedCornerShape(7.dp)),
                contentAlignment = Alignment.Center,
            ) {
                Text(
                    text = "K",
                    fontFamily = ArkPixelFamily,
                    fontSize = 14.sp,
                    color = c.coralInk,
                )
            }
            Text(
                text = vaultName.uppercase(),
                fontFamily = ArkPixelFamily,
                fontSize = 13.sp,
                color = c.ink,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
            )
        }

        Spacer(Modifier.weight(1f))

        // Active route status pill with 3DS green LED
        Row(
            modifier = Modifier
                .clip(RoundedCornerShape(99.dp))
                .background(c.surface)
                .border(1.dp, c.bezel, RoundedCornerShape(99.dp))
                .clickable(onClick = onRouteClick)
                .padding(horizontal = 10.dp, vertical = 5.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = Arrangement.spacedBy(6.dp),
        ) {
            Box(
                modifier = Modifier
                    .size(7.dp)
                    .clip(CircleShape)
                    .background(if (routeKind != null) c.ledGreen else c.muted),
            )
            Text(
                text = routeKind?.label ?: "OFFLINE",
                fontFamily = OpenMonoCondFamily,
                fontWeight = FontWeight.Bold,
                fontSize = 11.sp,
                color = if (routeKind != null) c.ink else c.muted,
            )
        }

        Spacer(Modifier.width(8.dp))

        Box(
            modifier = Modifier
                .clip(RoundedCornerShape(9.dp))
                .background(c.surface)
                .border(1.dp, c.bezel, RoundedCornerShape(9.dp))
                .clickable(onClick = onCycleTheme)
                .padding(horizontal = 9.dp, vertical = 5.dp),
        ) {
            Text(
                text = themeMode.label,
                fontFamily = ArkPixelFamily,
                fontSize = 10.sp,
                color = c.inkSoft,
            )
        }
    }
}

/** Recessed 3DS Upper Screen container. */
@Composable
fun DsTopScreen(
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    val c = LocalKivotosColors.current
    Column(
        modifier = modifier
            .fillMaxWidth()
            .background(c.bandBg)
            .padding(horizontal = 14.dp, vertical = 12.dp),
    ) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clip(RoundedCornerShape(16.dp))
                .background(c.screenBg)
                .border(1.5.dp, c.bezel, RoundedCornerShape(16.dp))
                .padding(14.dp),
            content = content,
        )
    }
}

/** Subtle 3DS Dual-Screen Hinge with L / R shoulder indicators (BRAND.md §2). */
@Composable
fun DsHinge(label: String) {
    val c = LocalKivotosColors.current
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(c.bg)
            .padding(horizontal = 14.dp, vertical = 7.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        DsShoulderTag("L")
        Box(
            modifier = Modifier
                .weight(1f)
                .height(1.5.dp)
                .background(c.bezel),
        )
        Box(
            modifier = Modifier
                .clip(RoundedCornerShape(99.dp))
                .background(c.bandBg)
                .border(1.dp, c.bezel, RoundedCornerShape(99.dp))
                .padding(horizontal = 10.dp, vertical = 2.dp),
        ) {
            Text(
                text = label.uppercase(),
                fontFamily = OpenMonoCondFamily,
                fontWeight = FontWeight.Bold,
                fontSize = 10.sp,
                letterSpacing = 1.sp,
                color = c.muted,
            )
        }
        Box(
            modifier = Modifier
                .weight(1f)
                .height(1.5.dp)
                .background(c.bezel),
        )
        DsShoulderTag("R")
    }
}

@Composable
private fun DsShoulderTag(text: String) {
    val c = LocalKivotosColors.current
    Box(
        modifier = Modifier
            .clip(RoundedCornerShape(6.dp))
            .background(c.surface)
            .border(1.dp, c.bezel, RoundedCornerShape(6.dp))
            .padding(horizontal = 7.dp, vertical = 2.dp),
    ) {
        Text(
            text = text,
            fontFamily = ArkPixelFamily,
            fontSize = 10.sp,
            color = c.muted,
        )
    }
}

/** Tactile 3DS physical tile with bottom key-shadow lip. */
@Composable
fun DsTile(
    modifier: Modifier = Modifier,
    selected: Boolean = false,
    onClick: (() -> Unit)? = null,
    content: @Composable ColumnScope.() -> Unit,
) {
    val c = LocalKivotosColors.current
    val shape = RoundedCornerShape(14.dp)
    val borderColor = if (selected) c.accentBlue else c.bezel
    val borderWidth = if (selected) 2.dp else 1.dp

    Column(
        modifier = modifier
            .drawBehind {
                drawRoundRect(
                    color = c.keyShadow,
                    topLeft = Offset(0f, 3.dp.toPx()),
                    size = Size(size.width, size.height),
                    cornerRadius = CornerRadius(14.dp.toPx(), 14.dp.toPx()),
                )
            }
            .clip(shape)
            .background(c.tileBg)
            .border(borderWidth, borderColor, shape)
            .let { base -> if (onClick != null) base.clickable(onClick = onClick) else base }
            .padding(12.dp),
        content = content,
    )
}

/** Tactile 3DS physical key button. */
@Composable
fun DsKeyButton(
    text: String,
    modifier: Modifier = Modifier,
    accent: Boolean = false,
    primary: Boolean = false,
    enabled: Boolean = true,
    onClick: () -> Unit,
) {
    val c = LocalKivotosColors.current
    val shape = RoundedCornerShape(10.dp)
    val bg = when {
        accent -> c.coralBg
        primary -> c.pillInkBg
        else -> c.surface
    }
    val fg = when {
        accent -> c.coralInk
        primary -> c.pillInkFg
        else -> c.ink
    }
    Box(
        modifier = modifier
            .drawBehind {
                if (enabled) {
                    drawRoundRect(
                        color = c.keyShadow,
                        topLeft = Offset(0f, 2.dp.toPx()),
                        size = Size(size.width, size.height),
                        cornerRadius = CornerRadius(10.dp.toPx(), 10.dp.toPx()),
                    )
                }
            }
            .clip(shape)
            .background(if (enabled) bg else bg.copy(alpha = 0.45f))
            .border(1.dp, if (accent || primary) c.bezel else c.bezel, shape)
            .clickable(enabled = enabled, onClick = onClick)
            .padding(horizontal = 14.dp, vertical = 10.dp),
        contentAlignment = Alignment.Center,
    ) {
        Text(
            text = text,
            fontFamily = ArkPixelFamily,
            fontSize = 12.sp,
            color = if (enabled) fg else fg.copy(alpha = 0.5f),
            maxLines = 1,
            overflow = TextOverflow.Ellipsis,
        )
    }
}

/** Functional BRAND.md micro-pill (OpenMono CondensedBold). */
@Composable
fun DsPill(
    text: String,
    bg: Color,
    fg: Color,
    modifier: Modifier = Modifier,
) {
    Box(
        modifier = modifier
            .clip(RoundedCornerShape(5.dp))
            .background(bg)
            .padding(horizontal = 7.dp, vertical = 2.dp),
    ) {
        Text(
            text = text.uppercase(),
            fontFamily = OpenMonoCondFamily,
            fontWeight = FontWeight.Bold,
            fontSize = 10.sp,
            letterSpacing = 0.6.sp,
            color = fg,
            maxLines = 1,
        )
    }
}

/** 3DS Bottom Touch Dock (HOME / Mods / Sync / Vault). */
@Composable
fun DsBottomDock(
    activeTab: String,
    onSelect: (String) -> Unit,
) {
    val c = LocalKivotosColors.current
    val items = listOf(
        Triple("home", "⌂", "HOME"),
        Triple("mods", "◈", "Mods"),
        Triple("sync", "⇅", "Sync"),
        Triple("connect", "⇄", "Vault"),
    )
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .background(c.bg)
            .padding(horizontal = 12.dp, vertical = 8.dp)
            .clip(RoundedCornerShape(16.dp))
            .background(c.bandBg)
            .border(1.dp, c.bezel, RoundedCornerShape(16.dp))
            .padding(5.dp),
        horizontalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        for ((id, icon, label) in items) {
            val selected = activeTab == id
            Column(
                modifier = Modifier
                    .weight(1f)
                    .clip(RoundedCornerShape(11.dp))
                    .background(if (selected) c.tileBg else Color.Transparent)
                    .border(
                        width = if (selected) 1.5.dp else 0.dp,
                        color = if (selected) c.accentBlue else Color.Transparent,
                        shape = RoundedCornerShape(11.dp),
                    )
                    .clickable { onSelect(id) }
                    .padding(vertical = 8.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(2.dp),
            ) {
                Text(
                    text = icon,
                    fontFamily = OpenMonoFamily,
                    fontSize = 13.sp,
                    color = if (selected) c.accentBlue else c.muted,
                )
                Text(
                    text = label,
                    fontFamily = ArkPixelFamily,
                    fontSize = 11.sp,
                    color = if (selected) c.ink else c.inkSoft,
                )
            }
        }
    }
}
