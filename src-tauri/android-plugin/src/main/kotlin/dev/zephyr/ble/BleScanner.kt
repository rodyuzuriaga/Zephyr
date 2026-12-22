package dev.zephyr.ble

import android.annotation.SuppressLint
import android.bluetooth.BluetoothAdapter
import android.bluetooth.le.ScanCallback
import android.bluetooth.le.ScanResult
import android.bluetooth.le.ScanSettings

data class BeaconHit(
    val address: String,
    val name: String,
    val rssi: Int,
    val chipset: String,
    val companyId: Int,
    val rawHex: String,
    val timestampMs: Long
)

class BleScanner(
    private val adapterProvider: () -> BluetoothAdapter?,
    private val onBeacon: (BeaconHit) -> Unit,
    private val onRadioError: (code: Int, message: String) -> Unit
) {
    companion object {
        const val HS_COMPANY_ID = 0x11AA
        const val PANCHIP_COMPANY_ID = 0xFFF0
    }

    private var scanning = false
    private var currentLowPower = false

    @SuppressLint("MissingPermission")
    fun start(lowPower: Boolean = false): Boolean {
        val adapter = adapterProvider() ?: return false
        if (!adapter.isEnabled) {
            return false
        }
        val scanner = adapter.bluetoothLeScanner ?: return false
        if (scanning && currentLowPower == lowPower) return true
        if (scanning) {
            stop()
        }

        val mode = if (lowPower) {
            ScanSettings.SCAN_MODE_LOW_POWER
        } else {
            ScanSettings.SCAN_MODE_LOW_LATENCY
        }

        val settings = ScanSettings.Builder()
            .setScanMode(mode)
            .setCallbackType(ScanSettings.CALLBACK_TYPE_ALL_MATCHES)
            .build()

        return try {
            scanner.startScan(null, settings, scanCallback)
            scanning = true
            currentLowPower = lowPower
            true
        } catch (e: Throwable) {
            onRadioError(-22, "Scan start error: ${e.message}")
            false
        }
    }

    @SuppressLint("MissingPermission")
    fun stop() {
        if (!scanning) return
        scanning = false
        try {
            adapterProvider()?.bluetoothLeScanner?.stopScan(scanCallback)
        } catch (_: Throwable) {
        }
    }

    private val scanCallback = object : ScanCallback() {
        @SuppressLint("MissingPermission")
        override fun onScanResult(callbackType: Int, result: ScanResult) {
            try {
                val record = result.scanRecord ?: return
                val hsData = record.getManufacturerSpecificData(HS_COMPANY_ID)
                val pcData = record.getManufacturerSpecificData(PANCHIP_COMPANY_ID)

                val (chipset, companyId, bytes) = when {
                    pcData != null && pcData.isNotEmpty() ->
                        Triple("pan_chip", PANCHIP_COMPANY_ID, pcData)
                    hsData != null && hsData.isNotEmpty() ->
                        Triple("hs16", HS_COMPANY_ID, hsData)
                    else -> return
                }

                val devName = try {
                    result.device?.name
                } catch (_: Throwable) {
                    null
                }
                val name = devName ?: record.deviceName ?: "Auto CaDA"
                val hex = bytes.joinToString(" ") { "%02X".format(it) }

                onBeacon(
                    BeaconHit(
                        address = result.device?.address ?: "00:00:00:00:00:00",
                        name = name.ifEmpty { "Auto CaDA" },
                        rssi = result.rssi,
                        chipset = chipset,
                        companyId = companyId,
                        rawHex = hex,
                        timestampMs = System.currentTimeMillis()
                    )
                )
            } catch (_: Throwable) {
            }
        }

        override fun onScanFailed(errorCode: Int) {
            scanning = false
            onRadioError(errorCode, "Scan failed ($errorCode)")
        }
    }
}
