package services

import kotlin.math.round

/*
 * Media health, so a drop in quality explains itself without anyone describing it: the 3 s
 * ConnectionQuality windows become, per link and direction, a media_health log every minute and a
 * stall log with the last 30 s when a watched screen stops. desktop-native/src/health.rs does the
 * same with the same names. Numbers only: never a name, room, address or window title; `link` is a
 * hash of the two socket ids, so the sharer's and the viewer's logs line up.
 */

/** 20 windows of 3 s: one report a minute. */
internal const val HEALTH_REPORT_WINDOWS = 20
private const val TIMELINE = 10

// A screen that moved at 8 fps or more and then shows under 1 stopped; a stall reports once a minute.
private const val MOVING_FPS = 8.0
private const val STOPPED_FPS = 1.0
private const val STALL_COOLDOWN = 20

// A link that lasted less than this says nothing worth a log when it goes.
private const val MIN_FLUSH_WINDOWS = 5

enum class HealthSide(
    val wire: String,
) {
    SEND("send"),
    RECEIVE("receive"),
}

/** One direction of one link at one moment. */
data class HealthReading(
    val atMs: Double,
    /** Encoded (send) or decoded (receive). */
    val frames: Double,
    val bytes: Double,
    val packets: Double = 0.0,
    val lost: Double = 0.0,
    val dropped: Double = 0.0,
    val freezes: Double = 0.0,
    val freezeSeconds: Double = 0.0,
    val cpuSeconds: Double = 0.0,
    val bandwidthSeconds: Double = 0.0,
    val workSeconds: Double = 0.0,
    val nack: Double = 0.0,
    val pli: Double = 0.0,
    val width: Double = 0.0,
    val height: Double = 0.0,
    val jitterMs: Double = 0.0,
    val rttMs: Double? = null,
    val availableKbps: Double? = null,
    val route: String? = null,
    val codec: String? = null,
)

private data class HealthWindow(
    val seconds: Double,
    val frames: Double,
    val bytes: Double,
    val packets: Double,
    val lost: Double,
    val dropped: Double,
    val freezes: Double,
    val freezeSeconds: Double,
    val cpuSeconds: Double,
    val bandwidthSeconds: Double,
    val workSeconds: Double,
    val nack: Double,
    val pli: Double,
    val rttMs: Double?,
) {
    val fps get() = frames / seconds
    val kbps get() = bytes * 8 / 1000 / seconds
    val lossPct get() = if (packets + lost > 0) lost / (packets + lost) * 100 else 0.0

    /**
     * Why a watched screen stopped, as far as the viewer sees; null when nothing arrived and
     * nothing was lost or asked again, which is how a still screen looks too.
     */
    fun stallHint(): String? =
        when {
            lost > 0 -> "loss"
            packets > 0 && pli > 0 -> "keyframe"
            packets > 0 && dropped > 0 -> "decode"
            packets > 0 -> "frames_late"
            nack > 0 || pli > 0 -> "no_packets"
            else -> null
        }

    companion object {
        /** Null when a counter went back: a new stream behind the same key starts over. */
        fun between(
            before: HealthReading,
            now: HealthReading,
        ): HealthWindow? {
            val seconds = (now.atMs - before.atMs) / 1000
            if (seconds <= 0) return null
            val deltas =
                listOf(
                    now.frames - before.frames,
                    now.bytes - before.bytes,
                    now.packets - before.packets,
                    now.dropped - before.dropped,
                    now.freezes - before.freezes,
                    now.freezeSeconds - before.freezeSeconds,
                    now.cpuSeconds - before.cpuSeconds,
                    now.bandwidthSeconds - before.bandwidthSeconds,
                    now.workSeconds - before.workSeconds,
                    now.nack - before.nack,
                    now.pli - before.pli,
                )
            if (deltas.any { it < 0 }) return null
            return HealthWindow(
                seconds,
                deltas[0],
                deltas[1],
                deltas[2],
                // Duplicates make packetsLost go down.
                (now.lost - before.lost).coerceAtLeast(0.0),
                deltas[3],
                deltas[4],
                deltas[5],
                deltas[6],
                deltas[7],
                deltas[8],
                deltas[9],
                deltas[10],
                now.rttMs,
            )
        }
    }
}

/** A log to send: its name and attributes, numbers as numbers. */
data class HealthLog(
    val name: String,
    val attributes: List<Pair<String, Any>>,
) {
    operator fun get(key: String): Any? = attributes.firstOrNull { it.first == key }?.second
}

/** Which direction of which link a reading belongs to; `stream` tells a re-share's new track apart. */
data class HealthKey(
    val peer: String,
    val side: HealthSide,
    val stream: String,
)

class MediaHealth {
    private class Track(
        var last: HealthReading,
    ) {
        val windows = mutableListOf<HealthWindow>()
        val timeline = ArrayDeque<HealthWindow>()
        var sinceStall = STALL_COOLDOWN
    }

    private val tracks = mutableMapOf<HealthKey, Track>()

    /** One round: every direction measured now; `viewers` is how many peers receive our screen. */
    fun observe(
        ownId: String,
        readings: Map<HealthKey, HealthReading>,
        viewers: Int,
    ): List<HealthLog> {
        val logs = mutableListOf<HealthLog>()
        readings.forEach { (key, reading) ->
            val link = linkId(ownId, key.peer)
            val track = tracks[key]
            val window = track?.let { HealthWindow.between(it.last, reading) }
            if (track == null || window == null) {
                tracks[key] = Track(reading)
                return@forEach
            }
            track.sinceStall++
            if (key.side == HealthSide.RECEIVE && track.sinceStall >= STALL_COOLDOWN) {
                val moving = track.timeline.size >= 2 && track.timeline.takeLast(2).all { it.fps >= MOVING_FPS }
                val hint = window.stallHint()
                if (moving && window.fps < STOPPED_FPS && hint != null) {
                    track.sinceStall = 0
                    logs += stall(link, hint, track.timeline + window, reading)
                }
            }
            track.timeline.addLast(window)
            if (track.timeline.size > TIMELINE) track.timeline.removeFirst()
            track.windows += window
            track.last = reading
            if (track.windows.size >= HEALTH_REPORT_WINDOWS) {
                logs += report(link, key.side, track.windows, track.last, viewers)
                track.windows.clear()
            }
        }
        // A link that went (a peer left, a share ended) reports what it had left.
        (tracks.keys - readings.keys).forEach { key ->
            val track = tracks.remove(key) ?: return@forEach
            if (track.windows.size >= MIN_FLUSH_WINDOWS) {
                logs += report(linkId(ownId, key.peer), key.side, track.windows, track.last, viewers)
            }
        }
        return logs
    }

    fun clear() = tracks.clear()
}

/** The same 12 hex digits on both ends of a link: FNV-1a over the two socket ids, sorted. */
fun linkId(
    a: String,
    b: String,
): String {
    val (first, second) = if (a <= b) a to b else b to a
    var hash = 0xcbf29ce484222325UL
    "$first|$second".encodeToByteArray().forEach { byte ->
        hash = hash xor byte.toUByte().toULong()
        hash *= 0x100000001b3UL
    }
    return hash.toString(16).padStart(16, '0').take(12)
}

private fun round1(value: Double): Double = round(value * 10) / 10

private fun report(
    link: String,
    side: HealthSide,
    windows: List<HealthWindow>,
    last: HealthReading,
    viewers: Int,
): HealthLog {
    val seconds = windows.sumOf { it.seconds }
    val frames = windows.sumOf { it.frames }
    val sorted = windows.map { it.fps }.sorted()
    val packets = windows.sumOf { it.packets }
    val lost = windows.sumOf { it.lost }
    val rtts = windows.mapNotNull { it.rttMs }
    val attributes =
        mutableListOf<Pair<String, Any>>(
            "side" to side.wire,
            "link" to link,
            "seconds" to round1(seconds),
            "fps" to round1(frames / seconds),
            "fps_min" to round1(sorted.first()),
            // The 10th percentile: the bad stretches a mean hides.
            "fps_p10" to round1(sorted[sorted.size / 10]),
            "kbps" to round1(windows.sumOf { it.bytes } * 8 / 1000 / seconds),
            "height" to last.height,
            "width" to last.width,
            "nack" to windows.sumOf { it.nack },
            "pli" to windows.sumOf { it.pli },
            // Milliseconds of encoding or decoding per frame: the GPU or CPU at its limit.
            "work_ms" to round1(if (frames > 0) windows.sumOf { it.workSeconds } * 1000 / frames else 0.0),
        )
    if (rtts.isNotEmpty()) {
        attributes += "rtt_ms" to round1(rtts.average())
        attributes += "rtt_max_ms" to round1(rtts.max())
    }
    last.route?.let { attributes += "route" to it }
    last.codec?.let { attributes += "codec" to it }
    when (side) {
        HealthSide.SEND -> {
            attributes += "cpu_limited_pct" to round1(windows.sumOf { it.cpuSeconds } / seconds * 100)
            attributes += "bandwidth_limited_pct" to round1(windows.sumOf { it.bandwidthSeconds } / seconds * 100)
            attributes += "viewers" to viewers
            last.availableKbps?.let { attributes += "available_kbps" to round1(it) }
        }

        HealthSide.RECEIVE -> {
            attributes += "loss_pct" to round1(if (packets + lost > 0) lost / (packets + lost) * 100 else 0.0)
            attributes += "dropped" to windows.sumOf { it.dropped }
            attributes += "freezes" to windows.sumOf { it.freezes }
            attributes += "freeze_seconds" to round1(windows.sumOf { it.freezeSeconds })
            attributes += "jitter_ms" to round1(last.jitterMs)
        }
    }
    return HealthLog("media_health", attributes)
}

private fun stall(
    link: String,
    hint: String,
    timeline: List<HealthWindow>,
    now: HealthReading,
): HealthLog {
    fun series(value: (HealthWindow) -> Double) = timeline.joinToString(",") { round(value(it)).toLong().toString() }
    val attributes =
        mutableListOf<Pair<String, Any>>(
            "side" to "receive",
            "link" to link,
            "hint" to hint,
            // Oldest first, one value per 3 s window.
            "fps_series" to series { it.fps },
            "kbps_series" to series { it.kbps },
            "loss_series" to series { it.lossPct },
            "rtt_series" to series { it.rttMs ?: 0.0 },
            "height" to now.height,
            "jitter_ms" to round1(now.jitterMs),
        )
    now.route?.let { attributes += "route" to it }
    now.codec?.let { attributes += "codec" to it }
    return HealthLog("stall", attributes)
}

/** A health reading from an RTCRtpSender's or RTCRtpReceiver's stats; null without the video stream. */
internal fun healthReading(
    side: HealthSide,
    stats: dynamic,
    atMs: Double,
): HealthReading? {
    var rtp: dynamic = null
    var selectedPairId: String? = null
    val pairs = mutableMapOf<String, dynamic>()
    val candidates = mutableMapOf<String, String?>()
    val wanted = if (side == HealthSide.SEND) "outbound-rtp" else "inbound-rtp"
    stats.forEach { stat: dynamic ->
        when (stat.type as? String) {
            wanted -> if (stat.kind == "video") rtp = stat
            "transport" -> (stat.selectedCandidatePairId as? String)?.let { selectedPairId = it }
            "candidate-pair" -> pairs[stat.id as String] = stat
            "local-candidate" -> candidates[stat.id as String] = stat.candidateType as? String
        }
    }
    if (rtp == null) return null
    // Firefox has no transport stats; it marks the pair itself.
    val pair: dynamic = selectedPairId?.let { pairs[it] } ?: pairs.values.firstOrNull { it.selected == true }

    fun number(
        source: dynamic,
        key: String,
    ): Double? = if (source == null) null else source[key] as? Double
    val r = rtp
    val localId = if (pair == null) null else pair.localCandidateId as? String
    val route = localId?.let { candidates[it] }?.let { if (it == "relay") "relay" else "direct" }
    val codec = (if (side == HealthSide.SEND) r.encoderImplementation else r.decoderImplementation) as? String
    val durations = r.qualityLimitationDurations
    return HealthReading(
        atMs = atMs,
        frames = number(r, if (side == HealthSide.SEND) "framesEncoded" else "framesDecoded") ?: return null,
        bytes = number(r, if (side == HealthSide.SEND) "bytesSent" else "bytesReceived") ?: return null,
        packets = number(r, "packetsReceived") ?: 0.0,
        lost = number(r, "packetsLost") ?: 0.0,
        dropped = number(r, "framesDropped") ?: 0.0,
        freezes = number(r, "freezeCount") ?: 0.0,
        freezeSeconds = number(r, "totalFreezesDuration") ?: 0.0,
        cpuSeconds = number(durations, "cpu") ?: 0.0,
        bandwidthSeconds = number(durations, "bandwidth") ?: 0.0,
        workSeconds = number(r, if (side == HealthSide.SEND) "totalEncodeTime" else "totalDecodeTime") ?: 0.0,
        nack = number(r, "nackCount") ?: 0.0,
        pli = number(r, "pliCount") ?: 0.0,
        width = number(r, "frameWidth") ?: 0.0,
        height = number(r, "frameHeight") ?: 0.0,
        jitterMs = (number(r, "jitter") ?: 0.0) * 1000,
        rttMs = number(pair, "currentRoundTripTime")?.takeIf { it > 0 }?.let { it * 1000 },
        availableKbps = number(pair, "availableOutgoingBitrate")?.takeIf { it > 0 }?.let { it / 1000 },
        route = route,
        codec = codec?.takeIf { it.isNotEmpty() },
    )
}
