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
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import me.alpefe.kivotos.data.ActiveEndpoint
import me.alpefe.kivotos.data.DiscoveredServer
import me.alpefe.kivotos.data.VaultProfile
import me.alpefe.kivotos.data.parseConnectUri
import me.alpefe.kivotos.ui.components.DsHinge
import me.alpefe.kivotos.ui.components.DsKeyButton
import me.alpefe.kivotos.ui.components.DsPill
import me.alpefe.kivotos.ui.components.DsTile
import me.alpefe.kivotos.ui.components.DsTopScreen
import me.alpefe.kivotos.ui.theme.ArkPixelFamily
import me.alpefe.kivotos.ui.theme.LocalKivotosColors
import me.alpefe.kivotos.ui.theme.OpenMonoCondFamily
import me.alpefe.kivotos.ui.theme.OpenMonoFamily

@Composable
fun ConnectScreen(
    profile: VaultProfile,
    activeEndpoint: ActiveEndpoint?,
    discovered: List<DiscoveredServer>,
    scanning: Boolean,
    connecting: Boolean,
    statusMessage: String?,
    errorMessage: String?,
    onRescanLan: () -> Unit,
    onPickDiscovered: (DiscoveredServer) -> Unit,
    onSaveAndConnect: (VaultProfile, String) -> Unit,
) {
    val c = LocalKivotosColors.current

    var lanUrl by remember(profile.lanUrl) { mutableStateOf(profile.lanUrl) }
    var tsUrl by remember(profile.tailscaleUrl) { mutableStateOf(profile.tailscaleUrl) }
    var pubUrl by remember(profile.publicUrl) { mutableStateOf(profile.publicUrl) }
    var password by remember { mutableStateOf("") }
    var basicUser by remember(profile.basicAuthUser) { mutableStateOf(profile.basicAuthUser) }
    var basicPass by remember(profile.basicAuthPass) { mutableStateOf(profile.basicAuthPass) }
    var deepLinkText by remember { mutableStateOf("") }
    var showProxyAuth by remember { mutableStateOf(profile.basicAuthUser.isNotBlank()) }

    val fieldColors = OutlinedTextFieldDefaults.colors(
        focusedBorderColor = c.accentBlue,
        unfocusedBorderColor = c.bezel,
        focusedTextColor = c.ink,
        unfocusedTextColor = c.ink,
        focusedContainerColor = c.tileBg,
        unfocusedContainerColor = c.surface,
        focusedLabelColor = c.accentBlue,
        unfocusedLabelColor = c.muted,
    )

    Column(
        modifier = Modifier
            .fillMaxSize()
            .background(c.bg)
            .verticalScroll(rememberScrollState()),
    ) {
        DsTopScreen {
            Row(
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                DsPill("VAULT LINK", c.coralBg, c.coralInk)
                if (activeEndpoint != null) {
                    DsPill("ACTIVE: ${activeEndpoint.kind.label}", c.limeBg, c.limeInk)
                }
            }
            Spacer(Modifier.height(8.dp))
            Text(
                text = if (activeEndpoint != null) activeEndpoint.info.name else "Conectar con Kivotos",
                fontFamily = ArkPixelFamily,
                fontSize = 20.sp,
                color = c.ink,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                text = activeEndpoint?.baseUrl
                    ?: "Descubre tu servidor en LAN (mDNS + UDP :7301) o configura Tailscale / DNS.",
                fontFamily = OpenMonoFamily,
                fontSize = 12.sp,
                color = c.inkSoft,
            )
        }

        DsHinge("Touch Deck · Discovery & Endpoints")

        Column(
            modifier = Modifier.padding(14.dp),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (!errorMessage.isNullOrBlank()) {
                DsTile(modifier = Modifier.fillMaxWidth()) {
                    Text(
                        text = errorMessage,
                        fontFamily = OpenMonoFamily,
                        fontSize = 12.sp,
                        color = c.dangerInk,
                    )
                }
            }
            if (!statusMessage.isNullOrBlank()) {
                DsTile(modifier = Modifier.fillMaxWidth()) {
                    Text(
                        text = statusMessage,
                        fontFamily = OpenMonoFamily,
                        fontSize = 12.sp,
                        color = c.ledGreen,
                    )
                }
            }

            // 1. LAN Discovery section
            DsTile(modifier = Modifier.fillMaxWidth()) {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    verticalAlignment = Alignment.CenterVertically,
                    horizontalArrangement = Arrangement.SpaceBetween,
                ) {
                    Column {
                        Text(
                            text = "LAN DISCOVERY",
                            fontFamily = OpenMonoCondFamily,
                            fontWeight = FontWeight.Bold,
                            fontSize = 11.sp,
                            color = c.muted,
                        )
                        Text(
                            text = if (scanning) "Buscando _kivotos._tcp + UDP :7301…"
                            else "${discovered.size} servidor(es) en LAN",
                            fontFamily = OpenMonoFamily,
                            fontSize = 12.sp,
                            color = c.inkSoft,
                        )
                    }
                    DsKeyButton(
                        text = if (scanning) "Buscando…" else "Buscar LAN",
                        enabled = !scanning,
                        onClick = onRescanLan,
                    )
                }

                if (discovered.isNotEmpty()) {
                    Spacer(Modifier.height(10.dp))
                    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                        for (srv in discovered) {
                            DsTile(
                                modifier = Modifier.fillMaxWidth(),
                                selected = lanUrl == srv.url,
                                onClick = {
                                    lanUrl = srv.url
                                    onPickDiscovered(srv)
                                },
                            ) {
                                Row(
                                    modifier = Modifier.fillMaxWidth(),
                                    horizontalArrangement = Arrangement.SpaceBetween,
                                    verticalAlignment = Alignment.CenterVertically,
                                ) {
                                    Column(modifier = Modifier.weight(1f)) {
                                        Text(
                                            text = srv.name,
                                            fontFamily = ArkPixelFamily,
                                            fontSize = 14.sp,
                                            color = c.ink,
                                        )
                                        Text(
                                            text = srv.url,
                                            fontFamily = OpenMonoFamily,
                                            fontSize = 11.sp,
                                            color = c.muted,
                                        )
                                    }
                                    Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                                        DsPill(srv.via, c.tealBg, c.tealInk)
                                        if (srv.authRequired) DsPill("PWD", c.amberBg, c.amberInk)
                                    }
                                }
                            }
                        }
                    }
                }
            }

            // 2. Quick paste kivotos://connect from Web UI Settings QR
            DsTile(modifier = Modifier.fillMaxWidth()) {
                Text(
                    text = "IMPORTAR ENLACE (QR / SETTINGS)",
                    fontFamily = OpenMonoCondFamily,
                    fontWeight = FontWeight.Bold,
                    fontSize = 11.sp,
                    color = c.muted,
                )
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    value = deepLinkText,
                    onValueChange = { deepLinkText = it },
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                    placeholder = {
                        Text("kivotos://connect?id=...&lan=...&ts=...&public=...", fontFamily = OpenMonoFamily, fontSize = 11.sp)
                    },
                    shape = RoundedCornerShape(10.dp),
                    colors = fieldColors,
                )
                Spacer(Modifier.height(8.dp))
                DsKeyButton(
                    text = "Aplicar enlace",
                    enabled = deepLinkText.trim().startsWith("kivotos://connect"),
                    onClick = {
                        val parsed = parseConnectUri(deepLinkText, profile)
                        if (parsed != null) {
                            lanUrl = parsed.lanUrl
                            tsUrl = parsed.tailscaleUrl
                            pubUrl = parsed.publicUrl
                            deepLinkText = ""
                            onSaveAndConnect(parsed, password)
                        }
                    },
                )
            }

            // 3. Multi-Endpoint Vault Profile (LAN + Tailscale + Public DNS)
            DsTile(modifier = Modifier.fillMaxWidth()) {
                Text(
                    text = "ENDPOINTS (AUTO-CAMBIO LAN → TAILSCALE → DNS)",
                    fontFamily = OpenMonoCondFamily,
                    fontWeight = FontWeight.Bold,
                    fontSize = 11.sp,
                    color = c.muted,
                )
                Spacer(Modifier.height(10.dp))

                OutlinedTextField(
                    value = lanUrl,
                    onValueChange = { lanUrl = it },
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                    label = { Text("LAN URL", fontFamily = OpenMonoFamily, fontSize = 11.sp) },
                    placeholder = { Text("http://192.168.1.50:7300", fontFamily = OpenMonoFamily, fontSize = 12.sp) },
                    shape = RoundedCornerShape(10.dp),
                    colors = fieldColors,
                )
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    value = tsUrl,
                    onValueChange = { tsUrl = it },
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                    label = { Text("Tailscale URL (opcional)", fontFamily = OpenMonoFamily, fontSize = 11.sp) },
                    placeholder = { Text("http://pc.tailnet.ts.net:7300", fontFamily = OpenMonoFamily, fontSize = 12.sp) },
                    shape = RoundedCornerShape(10.dp),
                    colors = fieldColors,
                )
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    value = pubUrl,
                    onValueChange = { pubUrl = it },
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                    label = { Text("DNS público HTTPS (opcional)", fontFamily = OpenMonoFamily, fontSize = 11.sp) },
                    placeholder = { Text("https://kivotos.alpefe.me", fontFamily = OpenMonoFamily, fontSize = 12.sp) },
                    shape = RoundedCornerShape(10.dp),
                    colors = fieldColors,
                )
                Spacer(Modifier.height(8.dp))
                OutlinedTextField(
                    value = password,
                    onValueChange = { password = it },
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                    visualTransformation = PasswordVisualTransformation(),
                    label = {
                        Text(
                            if (profile.bearerToken.isNotBlank()) "Contraseña del Vault (sesión activa)"
                            else "Contraseña del Vault (si está protegida)",
                            fontFamily = OpenMonoFamily,
                            fontSize = 11.sp,
                        )
                    },
                    shape = RoundedCornerShape(10.dp),
                    colors = fieldColors,
                )

                Spacer(Modifier.height(8.dp))
                DsKeyButton(
                    text = if (showProxyAuth) "Ocultar Basic Auth de proxy" else "+ Basic Auth (Caddy / Nginx)",
                    onClick = { showProxyAuth = !showProxyAuth },
                )

                if (showProxyAuth) {
                    Spacer(Modifier.height(8.dp))
                    OutlinedTextField(
                        value = basicUser,
                        onValueChange = { basicUser = it },
                        modifier = Modifier.fillMaxWidth(),
                        singleLine = true,
                        label = { Text("Proxy Basic Auth User", fontFamily = OpenMonoFamily, fontSize = 11.sp) },
                        shape = RoundedCornerShape(10.dp),
                        colors = fieldColors,
                    )
                    Spacer(Modifier.height(8.dp))
                    OutlinedTextField(
                        value = basicPass,
                        onValueChange = { basicPass = it },
                        modifier = Modifier.fillMaxWidth(),
                        singleLine = true,
                        visualTransformation = PasswordVisualTransformation(),
                        label = { Text("Proxy Basic Auth Password", fontFamily = OpenMonoFamily, fontSize = 11.sp) },
                        shape = RoundedCornerShape(10.dp),
                        colors = fieldColors,
                    )
                }

                Spacer(Modifier.height(14.dp))
                DsKeyButton(
                    text = if (connecting) "Conectando…" else "▶ Guardar y conectar",
                    accent = true,
                    enabled = !connecting && (lanUrl.isNotBlank() || tsUrl.isNotBlank() || pubUrl.isNotBlank()),
                    modifier = Modifier.fillMaxWidth(),
                    onClick = {
                        val next = profile.copy(
                            lanUrl = lanUrl.trim(),
                            tailscaleUrl = tsUrl.trim(),
                            publicUrl = pubUrl.trim(),
                            basicAuthUser = basicUser.trim(),
                            basicAuthPass = basicPass,
                        )
                        onSaveAndConnect(next, password)
                    },
                )
            }
        }
    }
}
