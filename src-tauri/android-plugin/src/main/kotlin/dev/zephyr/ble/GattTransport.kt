package dev.zephyr.ble

import android.annotation.SuppressLint
import android.bluetooth.BluetoothAdapter
import android.bluetooth.BluetoothDevice
import android.bluetooth.BluetoothGatt
import android.bluetooth.BluetoothGattCallback
import android.bluetooth.BluetoothGattCharacteristic
import android.bluetooth.BluetoothProfile
import android.content.Context
import android.os.Build
import java.util.UUID
import java.util.concurrent.atomic.AtomicBoolean

class GattTransport(
    private val context: Context,
    private val adapterProvider: () -> BluetoothAdapter?,
    private val onConnectionChanged: (connectedAddress: String?) -> Unit,
    private val onRadioError: (code: Int, message: String) -> Unit
) {
    private var gatt: BluetoothGatt? = null
    private var writeCharacteristic: BluetoothGattCharacteristic? = null
    private var targetAddress: String? = null
    private var serviceUuid: UUID? = null
    private var writeCharUuid: UUID? = null
    private val writeInFlight = AtomicBoolean(false)
    private val shouldAutoReconnect = AtomicBoolean(false)

    @SuppressLint("MissingPermission")
    fun connect(address: String, serviceUuidStr: String, writeCharUuidStr: String): Boolean {
        val adapter = adapterProvider() ?: run {
            onRadioError(-10, "BluetoothAdapter unavailable")
            return false
        }
        if (!adapter.isEnabled) {
            onRadioError(-11, "Bluetooth is disabled")
            return false
        }

        disconnect()
        targetAddress = address
        serviceUuid = UUID.fromString(serviceUuidStr)
        writeCharUuid = UUID.fromString(writeCharUuidStr)
        shouldAutoReconnect.set(true)

        return try {
            val device = adapter.getRemoteDevice(address)
            gatt = device.connectGatt(context, false, gattCallback, BluetoothDevice.TRANSPORT_LE)
            true
        } catch (e: Throwable) {
            onRadioError(-12, "connectGatt failed: ${e.message}")
            false
        }
    }

    @SuppressLint("MissingPermission")
    fun writeNoResponse(payload: ByteArray): Boolean {
        val activeGatt = gatt ?: return false
        val ch = writeCharacteristic ?: return false
        // Never allow stale joystick frames to build up a write queue.
        if (!writeInFlight.compareAndSet(false, true)) {
            return true
        }

        return try {
            val ok = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                activeGatt.writeCharacteristic(
                    ch,
                    payload,
                    BluetoothGattCharacteristic.WRITE_TYPE_NO_RESPONSE
                ) == BluetoothGatt.GATT_SUCCESS
            } else {
                @Suppress("DEPRECATION")
                ch.writeType = BluetoothGattCharacteristic.WRITE_TYPE_NO_RESPONSE
                @Suppress("DEPRECATION")
                ch.value = payload
                @Suppress("DEPRECATION")
                activeGatt.writeCharacteristic(ch)
            }
            if (!ok) {
                writeInFlight.set(false)
                onRadioError(-13, "GATT writeCharacteristic returned false")
            }
            ok
        } catch (e: Throwable) {
            writeInFlight.set(false)
            onRadioError(-14, "GATT write exception: ${e.message}")
            false
        }
    }

    @SuppressLint("MissingPermission")
    fun disconnect() {
        shouldAutoReconnect.set(false)
        writeInFlight.set(false)
        writeCharacteristic = null
        try {
            gatt?.disconnect()
            gatt?.close()
        } catch (_: Throwable) {
        }
        gatt = null
        onConnectionChanged(null)
    }

    private val gattCallback = object : BluetoothGattCallback() {
        @SuppressLint("MissingPermission")
        override fun onConnectionStateChange(g: BluetoothGatt, status: Int, newState: Int) {
            if (newState == BluetoothProfile.STATE_CONNECTED) {
                g.requestConnectionPriority(BluetoothGatt.CONNECTION_PRIORITY_HIGH)
                g.discoverServices()
                onConnectionChanged(g.device?.address)
            } else if (newState == BluetoothProfile.STATE_DISCONNECTED) {
                writeCharacteristic = null
                writeInFlight.set(false)
                onConnectionChanged(null)
                if (status != BluetoothGatt.GATT_SUCCESS) {
                    onRadioError(status, "GATT disconnected (status=$status)")
                }
                if (shouldAutoReconnect.get()) {
                    val addr = targetAddress
                    val svc = serviceUuid?.toString()
                    val chr = writeCharUuid?.toString()
                    if (addr != null && svc != null && chr != null) {
                        connect(addr, svc, chr)
                    }
                }
            }
        }

        override fun onServicesDiscovered(g: BluetoothGatt, status: Int) {
            if (status != BluetoothGatt.GATT_SUCCESS) {
                onRadioError(status, "GATT service discovery failed (status=$status)")
                return
            }
            val svc = serviceUuid?.let { g.getService(it) }
            val ch = writeCharUuid?.let { svc?.getCharacteristic(it) }
            if (ch == null) {
                onRadioError(-15, "Target GATT write characteristic not found")
            } else {
                writeCharacteristic = ch
            }
        }

        override fun onCharacteristicWrite(
            g: BluetoothGatt,
            characteristic: BluetoothGattCharacteristic,
            status: Int
        ) {
            writeInFlight.set(false)
            if (status != BluetoothGatt.GATT_SUCCESS) {
                onRadioError(status, "GATT write status=$status")
            }
        }
    }
}
