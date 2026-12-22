package dev.zephyr.ble

import android.Manifest
import android.app.Activity
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothManager
import android.content.Context
import android.content.pm.PackageManager
import android.location.LocationManager
import android.os.Build
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat

/**
 * Native Android BLE radio facade designed to attach directly to Tauri v2 Android plugins.
 * Eliminates legacy Nordic scanner blocking and exposes both Advertising (0xC200) and GATT.
 */
class ZephyrBleBridge(
    private val activity: Activity,
    private val onBeacon: (BeaconHit) -> Unit,
    private val onConnectionChanged: (String?) -> Unit,
    private val onRadioError: (Int, String) -> Unit
) {
    private val btManager: BluetoothManager? =
        activity.getSystemService(Context.BLUETOOTH_SERVICE) as? BluetoothManager

    private fun adapter(): BluetoothAdapter? = btManager?.adapter

    val advertise = AdvertiseTransport(::adapter, onRadioError)
    val gatt = GattTransport(activity.applicationContext, ::adapter, onConnectionChanged, onRadioError)
    val scanner = BleScanner(::adapter, onBeacon, onRadioError)

    fun requiredPermissions(): List<String> {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            listOf(
                Manifest.permission.BLUETOOTH_SCAN,
                Manifest.permission.BLUETOOTH_ADVERTISE,
                Manifest.permission.BLUETOOTH_CONNECT,
                Manifest.permission.ACCESS_FINE_LOCATION
            )
        } else {
            listOf(
                Manifest.permission.ACCESS_FINE_LOCATION,
                Manifest.permission.BLUETOOTH,
                Manifest.permission.BLUETOOTH_ADMIN
            )
        }
    }

    fun missingPermissions(): List<String> {
        return requiredPermissions().filter { perm ->
            ContextCompat.checkSelfPermission(activity, perm) != PackageManager.PERMISSION_GRANTED
        }
    }

    fun requestMissingPermissions(requestCode: Int = 9401) {
        val missing = missingPermissions()
        if (missing.isNotEmpty()) {
            ActivityCompat.requestPermissions(activity, missing.toTypedArray(), requestCode)
        }
    }

    fun isBluetoothEnabled(): Boolean = adapter()?.isEnabled == true

    fun isLocationEnabled(): Boolean {
        val lm = activity.getSystemService(Context.LOCATION_SERVICE) as? LocationManager
            ?: return false
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.P) {
            lm.isLocationEnabled
        } else {
            @Suppress("DEPRECATION")
            lm.isProviderEnabled(LocationManager.GPS_PROVIDER) ||
                lm.isProviderEnabled(LocationManager.NETWORK_PROVIDER)
        }
    }

    fun isAdvertisingSupported(): Boolean = adapter()?.isMultipleAdvertisementSupported == true

    fun shutdown() {
        scanner.stop()
        advertise.stop()
        gatt.disconnect()
    }
}
