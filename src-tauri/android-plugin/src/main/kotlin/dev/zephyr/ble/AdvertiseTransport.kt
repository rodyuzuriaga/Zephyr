package dev.zephyr.ble

import android.annotation.SuppressLint
import android.bluetooth.BluetoothAdapter
import android.bluetooth.le.AdvertiseCallback
import android.bluetooth.le.AdvertiseData
import android.bluetooth.le.AdvertiseSettings
import android.bluetooth.le.AdvertisingSet
import android.bluetooth.le.AdvertisingSetCallback
import android.bluetooth.le.AdvertisingSetParameters
import android.bluetooth.le.BluetoothLeAdvertiser
import android.os.Build
import android.os.Handler
import java.util.concurrent.atomic.AtomicBoolean
import java.util.concurrent.atomic.AtomicInteger
import java.util.concurrent.atomic.AtomicLong
import java.util.concurrent.atomic.AtomicReference

/**
 * Hardware-paced, latest-wins (depth-1, ZERO sequential queue) BLE Advertising transport.
 *
 * Key RF invariant:
 *   BLE INTERVAL_MIN = 100 ms (160 * 0.625 ms). Updating AdvertisingData faster than 100 ms
 *   aborts the in-progress broadcast before channel 38 transmits, starving the CaDA receiver.
 *   Enforcing MIN_AIRTIME_MS = 110 ms guarantees every frame gets at least one complete RF
 *   airtime window, while overwriting stale intermediate inputs in a single atomic slot.
 *   Urgent frames (STOP / Neutral / E-STOP) bypass the airtime wait immediately.
 */
class AdvertiseTransport(
    private val adapterProvider: () -> BluetoothAdapter?,
    private val onRadioError: (code: Int, message: String) -> Unit
) {
    companion object {
        private const val STATE_IDLE = 0
        private const val STATE_STARTING = 1
        private const val STATE_ACTIVE = 2
        private const val MIN_AIRTIME_MS = 110L
        private const val BACKOFF_MS = 350L
        private const val INFLIGHT_TIMEOUT_MS = 180L
    }

    private data class Slot(val companyId: Int, val payload: ByteArray, val urgent: Boolean)

    private val state = AtomicInteger(STATE_IDLE)
    private val backoffUntilMs = AtomicLong(0L)
    private val lastPushMs = AtomicLong(0L)
    private val activeSet = AtomicReference<AdvertisingSet?>(null)
    private val updateInFlight = AtomicBoolean(false)
    private val inFlightSinceMs = AtomicLong(0L)
    private val latestSlot = AtomicReference<Slot?>(null)
    private val flushScheduled = AtomicBoolean(false)

    @Volatile private var rfHandler: Handler? = null
    @Volatile private var setCallback: AdvertisingSetCallback? = null
    @Volatile private var legacyCallback: AdvertiseCallback? = null
    @Volatile private var lastSentCompanyId: Int = -1
    @Volatile private var lastSentBytes: ByteArray? = null

    private val deferredFlushRunnable = Runnable {
        flushScheduled.set(false)
        val slot = latestSlot.getAndSet(null) ?: return@Runnable
        sendPayloadInternal(slot.companyId, slot.payload, slot.urgent)
    }

    fun attachHandler(handler: Handler?) {
        rfHandler = handler
    }

    fun isActive(): Boolean = state.get() == STATE_ACTIVE

    fun sendPayload(companyId: Int, payload: ByteArray, urgent: Boolean = false): Boolean {
        return sendPayloadInternal(companyId, payload, urgent)
    }

    @SuppressLint("MissingPermission")
    private fun sendPayloadInternal(companyId: Int, payload: ByteArray, urgent: Boolean): Boolean {
        val now = System.currentTimeMillis()
        if (now < backoffUntilMs.get()) {
            latestSlot.set(Slot(companyId, payload, urgent))
            return false
        }

        val advertiser = getAdvertiser() ?: run {
            state.set(STATE_IDLE)
            activeSet.set(null)
            backoffUntilMs.set(now + BACKOFF_MS)
            return false
        }

        // Identical payload already live in BLE silicon -> 0 IPC, 0 CPU, 0 heat.
        if (state.get() == STATE_ACTIVE &&
            companyId == lastSentCompanyId &&
            lastSentBytes != null &&
            payload.contentEquals(lastSentBytes)
        ) {
            return true
        }

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            return when (state.get()) {
                STATE_ACTIVE -> {
                    val currentSet = activeSet.get()
                    if (currentSet == null) {
                        state.set(STATE_IDLE)
                        return false
                    }
                    if (updateInFlight.get() && (now - inFlightSinceMs.get() > INFLIGHT_TIMEOUT_MS)) {
                        updateInFlight.set(false)
                    }

                    // Enforce hardware 110ms airtime window unless urgent (STOP/neutral).
                    val sinceLast = now - lastPushMs.get()
                    if (!urgent && sinceLast < MIN_AIRTIME_MS) {
                        latestSlot.set(Slot(companyId, payload, false))
                        scheduleDeferredFlush(MIN_AIRTIME_MS - sinceLast)
                        return true
                    }

                    if (!updateInFlight.compareAndSet(false, true)) {
                        // Latest-wins overwrite: discard any older unsent frame.
                        latestSlot.set(Slot(companyId, payload, urgent))
                        return true
                    }
                    pushDataToActiveSet(currentSet, companyId, payload)
                }
                STATE_STARTING -> {
                    latestSlot.set(Slot(companyId, payload, urgent))
                    true
                }
                else -> {
                    if (!state.compareAndSet(STATE_IDLE, STATE_STARTING)) {
                        latestSlot.set(Slot(companyId, payload, urgent))
                        return true
                    }
                    lastPushMs.set(now)
                    lastSentCompanyId = companyId
                    lastSentBytes = payload.copyOf()
                    startExtendedAdvertising(advertiser, buildAdvertiseData(companyId, payload))
                }
            }
        }

        val sinceLast = now - lastPushMs.get()
        if (!urgent && sinceLast < MIN_AIRTIME_MS) {
            latestSlot.set(Slot(companyId, payload, false))
            scheduleDeferredFlush(MIN_AIRTIME_MS - sinceLast)
            return true
        }
        lastPushMs.set(now)
        lastSentCompanyId = companyId
        lastSentBytes = payload.copyOf()
        return sendLegacyAdvertising(advertiser, buildAdvertiseData(companyId, payload))
    }

    private fun scheduleDeferredFlush(delayMs: Long) {
        val h = rfHandler ?: return
        if (flushScheduled.compareAndSet(false, true)) {
            h.postDelayed(deferredFlushRunnable, delayMs.coerceIn(10L, MIN_AIRTIME_MS))
        }
    }

    @SuppressLint("MissingPermission")
    private fun pushDataToActiveSet(
        currentSet: AdvertisingSet,
        companyId: Int,
        payload: ByteArray
    ): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return false
        val now = System.currentTimeMillis()
        inFlightSinceMs.set(now)
        lastPushMs.set(now)
        return try {
            currentSet.setAdvertisingData(buildAdvertiseData(companyId, payload))
            lastSentCompanyId = companyId
            lastSentBytes = payload.copyOf()
            true
        } catch (e: Throwable) {
            updateInFlight.set(false)
            resetAfterError(-2, "setAdvertisingData: ${e.message}")
            false
        }
    }

    private fun buildAdvertiseData(companyId: Int, payload: ByteArray): AdvertiseData {
        return AdvertiseData.Builder()
            .setIncludeDeviceName(false)
            .setIncludeTxPowerLevel(false)
            .addManufacturerData(companyId, payload)
            .build()
    }

    @SuppressLint("MissingPermission")
    private fun startExtendedAdvertising(
        advertiser: BluetoothLeAdvertiser,
        initialData: AdvertiseData
    ): Boolean {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.O) return false
        val params = AdvertisingSetParameters.Builder()
            .setLegacyMode(true)
            .setConnectable(true)
            .setScannable(true)
            .setInterval(AdvertisingSetParameters.INTERVAL_MIN)
            .setTxPowerLevel(AdvertisingSetParameters.TX_POWER_HIGH)
            .build()

        val cb = object : AdvertisingSetCallback() {
            override fun onAdvertisingSetStarted(
                advertisingSet: AdvertisingSet?,
                txPower: Int,
                status: Int
            ) {
                if (status == ADVERTISE_SUCCESS && advertisingSet != null) {
                    activeSet.set(advertisingSet)
                    updateInFlight.set(false)
                    state.set(STATE_ACTIVE)
                    latestSlot.getAndSet(null)?.let { slot ->
                        if (slot.urgent) {
                            if (updateInFlight.compareAndSet(false, true)) {
                                pushDataToActiveSet(advertisingSet, slot.companyId, slot.payload)
                            }
                        } else {
                            latestSlot.set(slot)
                            scheduleDeferredFlush(MIN_AIRTIME_MS)
                        }
                    }
                } else {
                    resetAfterError(status, "AdvertisingSet start status=$status")
                }
            }

            override fun onAdvertisingDataSet(advertisingSet: AdvertisingSet?, status: Int) {
                updateInFlight.set(false)
                if (status != ADVERTISE_SUCCESS) {
                    resetAfterError(status, "AdvertisingData status=$status")
                    return
                }
                val next = latestSlot.getAndSet(null) ?: return
                val current = advertisingSet ?: activeSet.get() ?: return
                if (state.get() != STATE_ACTIVE) return

                val sinceLast = System.currentTimeMillis() - lastPushMs.get()
                if (next.urgent || sinceLast >= MIN_AIRTIME_MS) {
                    if (updateInFlight.compareAndSet(false, true)) {
                        pushDataToActiveSet(current, next.companyId, next.payload)
                    }
                } else {
                    latestSlot.set(next)
                    scheduleDeferredFlush(MIN_AIRTIME_MS - sinceLast)
                }
            }

            override fun onAdvertisingSetStopped(advertisingSet: AdvertisingSet?) {
                activeSet.set(null)
                updateInFlight.set(false)
                state.set(STATE_IDLE)
                lastSentBytes = null
            }
        }
        setCallback = cb
        return try {
            advertiser.startAdvertisingSet(params, initialData, null, null, null, cb)
            true
        } catch (e: Throwable) {
            resetAfterError(-3, "startAdvertisingSet: ${e.message}")
            false
        }
    }

    @SuppressLint("MissingPermission")
    private fun sendLegacyAdvertising(
        advertiser: BluetoothLeAdvertiser,
        data: AdvertiseData
    ): Boolean {
        legacyCallback?.let { cb ->
            try {
                advertiser.stopAdvertising(cb)
            } catch (_: Throwable) {
            }
        }
        val settings = AdvertiseSettings.Builder()
            .setAdvertiseMode(AdvertiseSettings.ADVERTISE_MODE_LOW_LATENCY)
            .setTxPowerLevel(AdvertiseSettings.ADVERTISE_TX_POWER_HIGH)
            .setConnectable(true)
            .setTimeout(0)
            .build()

        val cb = object : AdvertiseCallback() {
            override fun onStartFailure(errorCode: Int) {
                resetAfterError(errorCode, "Legacy Advertise code=$errorCode")
            }
        }
        legacyCallback = cb
        return try {
            advertiser.startAdvertising(settings, data, cb)
            true
        } catch (e: Throwable) {
            resetAfterError(-4, "Legacy startAdvertising: ${e.message}")
            false
        }
    }

    private fun resetAfterError(code: Int, message: String) {
        activeSet.set(null)
        updateInFlight.set(false)
        state.set(STATE_IDLE)
        lastSentBytes = null
        backoffUntilMs.set(System.currentTimeMillis() + BACKOFF_MS)
        onRadioError(code, message)
    }

    @SuppressLint("MissingPermission")
    fun stop() {
        rfHandler?.removeCallbacks(deferredFlushRunnable)
        flushScheduled.set(false)
        latestSlot.set(null)
        updateInFlight.set(false)
        lastSentBytes = null
        lastSentCompanyId = -1
        val advertiser = getAdvertiser()
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.O) {
            val cb = setCallback
            setCallback = null
            activeSet.set(null)
            state.set(STATE_IDLE)
            if (cb != null) {
                try {
                    advertiser?.stopAdvertisingSet(cb)
                } catch (_: Throwable) {
                }
            }
        }
        val lcb = legacyCallback
        legacyCallback = null
        if (lcb != null) {
            try {
                advertiser?.stopAdvertising(lcb)
            } catch (_: Throwable) {
            }
        }
    }

    private fun getAdvertiser(): BluetoothLeAdvertiser? {
        val adapter = adapterProvider() ?: return null
        if (!adapter.isEnabled) return null
        return adapter.bluetoothLeAdvertiser
    }
}
