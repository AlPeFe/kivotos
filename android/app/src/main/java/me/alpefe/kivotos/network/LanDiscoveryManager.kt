package me.alpefe.kivotos.network

import android.content.Context
import android.net.nsd.NsdManager
import android.net.nsd.NsdServiceInfo
import android.net.wifi.WifiManager
import android.os.Build
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import me.alpefe.kivotos.data.DiscoveredServer
import org.json.JSONObject
import java.net.DatagramPacket
import java.net.DatagramSocket
import java.net.Inet4Address
import java.net.InetAddress
import java.net.NetworkInterface

/**
 * Dual-layer LAN discovery mirroring kiku's strategy:
 * 1. mDNS / DNS-SD (`_kivotos._tcp.`) via Android's native [NsdManager]
 * 2. UDP broadcast probe (`KIVOTOS_DISCOVER` -> `:7301`) for routers/APs that drop multicast
 */
class LanDiscoveryManager(private val context: Context) {

    private val _servers = MutableStateFlow<List<DiscoveredServer>>(emptyList())
    val servers: StateFlow<List<DiscoveredServer>> = _servers.asStateFlow()

    private val _scanning = MutableStateFlow(false)
    val scanning: StateFlow<Boolean> = _scanning.asStateFlow()

    private var nsdManager: NsdManager? = null
    private var discoveryListener: NsdManager.DiscoveryListener? = null
    private var multicastLock: WifiManager.MulticastLock? = null
    private var udpJob: Job? = null

    fun start(scope: CoroutineScope) {
        stop()
        _servers.value = emptyList()
        _scanning.value = true

        acquireMulticastLock()
        startNsd()
        startUdpProbe(scope)
    }

    fun stop() {
        _scanning.value = false
        udpJob?.cancel()
        udpJob = null

        discoveryListener?.let { listener ->
            runCatching { nsdManager?.stopServiceDiscovery(listener) }
        }
        discoveryListener = null
        releaseMulticastLock()
    }

    private fun mergeServer(found: DiscoveredServer) {
        val current = _servers.value.toMutableList()
        val existingIdx = current.indexOfFirst {
            (found.vaultId.isNotBlank() && it.vaultId == found.vaultId) ||
                (it.host == found.host && it.port == found.port)
        }
        if (existingIdx >= 0) {
            current[existingIdx] = found
        } else {
            current.add(found)
        }
        _servers.value = current
    }

    private fun acquireMulticastLock() {
        runCatching {
            val wifi = context.applicationContext.getSystemService(Context.WIFI_SERVICE) as? WifiManager
            multicastLock = wifi?.createMulticastLock("kivotos-mdns")?.apply {
                setReferenceCounted(false)
                acquire()
            }
        }
    }

    private fun releaseMulticastLock() {
        runCatching {
            if (multicastLock?.isHeld == true) multicastLock?.release()
        }
        multicastLock = null
    }

    @Suppress("DEPRECATION")
    private fun startNsd() {
        runCatching {
            val mgr = context.getSystemService(Context.NSD_SERVICE) as? NsdManager ?: return
            nsdManager = mgr
            val listener = object : NsdManager.DiscoveryListener {
                override fun onDiscoveryStarted(serviceType: String) {}
                override fun onDiscoveryStopped(serviceType: String) {}
                override fun onStartDiscoveryFailed(serviceType: String, errorCode: Int) {
                    runCatching { mgr.stopServiceDiscovery(this) }
                }
                override fun onStopDiscoveryFailed(serviceType: String, errorCode: Int) {}
                override fun onServiceLost(serviceInfo: NsdServiceInfo) {}

                override fun onServiceFound(serviceInfo: NsdServiceInfo) {
                    if (!serviceInfo.serviceType.contains("_kivotos")) return
                    mgr.resolveService(
                        serviceInfo,
                        object : NsdManager.ResolveListener {
                            override fun onResolveFailed(info: NsdServiceInfo, errorCode: Int) {}
                            override fun onServiceResolved(info: NsdServiceInfo) {
                                val host = resolveHostAddress(info) ?: return
                                val port = info.port.takeIf { it > 0 } ?: 7300
                                val attrs = info.attributes
                                val id = attrs["id"]?.decodeToString().orEmpty()
                                val name = attrs["name"]?.decodeToString()
                                    ?.takeIf { it.isNotBlank() } ?: info.serviceName
                                val auth = attrs["auth"]?.decodeToString() == "1"
                                mergeServer(
                                    DiscoveredServer(
                                        vaultId = id,
                                        name = name,
                                        host = host,
                                        port = port,
                                        authRequired = auth,
                                        via = "mDNS",
                                    ),
                                )
                            }
                        },
                    )
                }
            }
            discoveryListener = listener
            mgr.discoverServices(SERVICE_TYPE, NsdManager.PROTOCOL_DNS_SD, listener)
        }
    }

    @Suppress("DEPRECATION")
    private fun resolveHostAddress(info: NsdServiceInfo): String? {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            val v4 = info.hostAddresses.firstOrNull { it is Inet4Address && !it.isLoopbackAddress }
            if (v4 != null) return v4.hostAddress
        }
        return info.host?.hostAddress
    }

    private fun startUdpProbe(scope: CoroutineScope) {
        udpJob = scope.launch(Dispatchers.IO) {
            var socket: DatagramSocket? = null
            try {
                socket = DatagramSocket().apply {
                    broadcast = true
                    soTimeout = 1800
                }
                val probe = UDP_PROBE.toByteArray(Charsets.UTF_8)
                val targets = buildSet {
                    add(InetAddress.getByName("255.255.255.255"))
                    runCatching {
                        val ifaces = NetworkInterface.getNetworkInterfaces()
                        while (ifaces.hasMoreElements()) {
                            val iface = ifaces.nextElement()
                            if (!iface.isUp || iface.isLoopback) continue
                            for (addr in iface.interfaceAddresses) {
                                addr.broadcast?.let { add(it) }
                            }
                        }
                    }
                }
                for (target in targets) {
                    runCatching {
                        socket.send(DatagramPacket(probe, probe.size, target, UDP_PORT))
                    }
                }

                val buf = ByteArray(1024)
                val deadline = System.currentTimeMillis() + 2400L
                while (isActive && System.currentTimeMillis() < deadline) {
                    val packet = DatagramPacket(buf, buf.size)
                    try {
                        socket.receive(packet)
                        val text = String(packet.data, 0, packet.length, Charsets.UTF_8).trim()
                        val obj = JSONObject(text)
                        if (obj.optString("service") == "kivotos") {
                            val host = packet.address.hostAddress ?: continue
                            mergeServer(
                                DiscoveredServer(
                                    vaultId = obj.optString("id", ""),
                                    name = obj.optString("name", "kivotos"),
                                    host = host,
                                    port = obj.optInt("port", 7300),
                                    authRequired = obj.optBoolean("auth", false),
                                    via = "UDP",
                                ),
                            )
                        }
                    } catch (_: Exception) {
                        // timeout or malformed packet; continue until deadline
                    }
                }
            } catch (_: Exception) {
                // LAN permission not granted or network unavailable
            } finally {
                runCatching { socket?.close() }
                _scanning.value = false
            }
        }
    }

    companion object {
        const val SERVICE_TYPE = "_kivotos._tcp."
        const val UDP_PORT = 7301
        const val UDP_PROBE = "KIVOTOS_DISCOVER"
    }
}
