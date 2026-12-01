package services

import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertNotEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

class MediaHealthTest {
    private fun receive(
        atMs: Double,
        frames: Double,
        packets: Double,
        lost: Double,
    ) = HealthReading(atMs, frames, packets * 1_000, packets = packets, lost = lost, rttMs = 40.0, height = 1080.0)

    private val key = HealthKey("peer", HealthSide.RECEIVE, "t")

    private fun feed(
        health: MediaHealth,
        readings: List<HealthReading>,
    ): List<HealthLog> = readings.flatMap { health.observe("me", mapOf(key to it), 1) }

    private fun moving(count: Int) = (0 until count).map { receive(it * 3_000.0, it * 90.0, it * 300.0, 0.0) }

    @Test
    fun bothEndsOfALinkGetTheSameId() {
        assertEquals(linkId("abc", "xyz"), linkId("xyz", "abc"))
        assertNotEquals(linkId("abc", "xyz"), linkId("abc", "xyw"))
        // Pinned: desktop-native/src/health.rs computes the same value.
        assertEquals("1617ad6c6567", linkId("socket-a", "socket-b"))
    }

    @Test
    fun aMinuteOfWindowsMakesOneReport() {
        val logs = feed(MediaHealth(), (0..20).map { receive(it * 3_000.0, it * 90.0, it * 300.0, it * 3.0) })
        assertEquals(1, logs.size)
        assertEquals("media_health", logs[0].name)
        assertEquals(30.0, logs[0]["fps"])
        assertEquals(60.0, logs[0]["seconds"])
        assertEquals(1.0, logs[0]["loss_pct"])
        assertEquals(40.0, logs[0]["rtt_ms"])
        assertEquals("receive", logs[0]["side"])
    }

    @Test
    fun aMovingScreenThatStopsWithLossReportsAStallOnce() {
        val readings = moving(4) + receive(12_000.0, 270.0, 920.0, 40.0) + receive(15_000.0, 270.0, 940.0, 80.0)
        val logs = feed(MediaHealth(), readings)
        assertEquals(1, logs.size)
        assertEquals("stall", logs[0].name)
        assertEquals("loss", logs[0]["hint"])
        assertEquals("30,30,30,0", logs[0]["fps_series"])
    }

    @Test
    fun aStillScreenIsNotAStall() {
        assertTrue(feed(MediaHealth(), moving(4) + receive(12_000.0, 270.0, 900.0, 0.0)).isEmpty())
    }

    @Test
    fun aCounterThatGoesBackStartsOverAndALinkThatGoesFlushes() {
        val health = MediaHealth()
        assertTrue(feed(health, moving(8) + receive(24_000.0, 10.0, 10.0, 0.0)).isEmpty())
        val again = (1..6).map { receive(24_000.0 + it * 3_000.0, 10.0 + it * 90.0, 10.0 + it * 300.0, 0.0) }
        assertTrue(feed(health, again).isEmpty())
        val logs = health.observe("me", emptyMap(), 0)
        assertEquals(1, logs.size)
        assertEquals(18.0, logs[0]["seconds"])
    }

    @Test
    fun readingsComeFromASendersStats() {
        val stats =
            js(
                """new Map([
                ["o", {type: "outbound-rtp", kind: "video", framesEncoded: 900, bytesSent: 1000000, frameHeight: 1080,
                       encoderImplementation: "NVENC", qualityLimitationDurations: {cpu: 1.5, bandwidth: 0}}],
                ["tr", {type: "transport", selectedCandidatePairId: "p"}],
                ["p", {type: "candidate-pair", id: "p", localCandidateId: "l", currentRoundTripTime: 0.05,
                       availableOutgoingBitrate: 2500000}],
                ["l", {type: "local-candidate", id: "l", candidateType: "relay"}]
            ])""",
            )
        val reading = healthReading(HealthSide.SEND, stats, 1.0)!!
        assertEquals(900.0, reading.frames)
        assertEquals(1.5, reading.cpuSeconds)
        assertEquals(50.0, reading.rttMs)
        assertEquals(2_500.0, reading.availableKbps)
        assertEquals("relay", reading.route)
        assertEquals("NVENC", reading.codec)
        assertNull(healthReading(HealthSide.RECEIVE, stats, 1.0))
    }
}
