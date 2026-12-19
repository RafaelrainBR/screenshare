package screenshare.server

import io.kotest.core.spec.style.FunSpec
import io.kotest.matchers.shouldBe
import io.ktor.websocket.Frame
import io.ktor.websocket.WebSocketExtension
import io.ktor.websocket.WebSocketSession
import io.ktor.websocket.readText
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.channels.ReceiveChannel
import kotlinx.coroutines.channels.SendChannel
import kotlinx.coroutines.delay
import kotlinx.serialization.json.Json
import screenshare.common.Packet
import screenshare.common.ScreenShareInfo
import kotlin.coroutines.CoroutineContext

/** A socket that keeps what the room sends, as packet types. */
private class FakeSession : WebSocketSession {
    val sent = Channel<Frame>(Channel.UNLIMITED)
    override val coroutineContext: CoroutineContext = Job() + Dispatchers.Unconfined
    override val extensions: List<WebSocketExtension<*>> = emptyList()
    override var masking = false
    override var maxFrameSize = Long.MAX_VALUE
    override val incoming: ReceiveChannel<Frame> = Channel()
    override val outgoing: SendChannel<Frame> = sent

    override suspend fun flush() = Unit

    @Deprecated("Use cancel() instead.", ReplaceWith("cancel()"))
    override fun terminate() = Unit

    fun packets(): List<Packet> =
        generateSequence { sent.tryReceive().getOrNull() }
            .map { Json.decodeFromString<Packet>((it as Frame.Text).readText()) }
            .toList()
}

private suspend fun FakeSession.drained(): List<Packet> {
    delay(50)
    return packets()
}

class RoomScreenSharesSpec : FunSpec({
    val shares = listOf(ScreenShareInfo("screen", "Tela 1", "screen"), ScreenShareInfo("screen-2", "Chrome", "window"))

    test("only clientVersion 5+ hears of versions and screen shares") {
        val room = Room("r", scope = CoroutineScope(Dispatchers.Unconfined))
        val (sharerSocket, newSocket, oldSocket) = Triple(FakeSession(), FakeSession(), FakeSession())
        val sharer = RoomUser("s", sharerSocket, "Ana", clientVersion = 5)
        room.addUser(sharer)
        room.consumePacket(sharer, Packet.SendScreenShares("r", shares))

        val newcomer = RoomUser("n", newSocket, "Bia", clientVersion = 5)
        val old = RoomUser("o", oldSocket, "Caio", clientVersion = 4)
        room.addUser(newcomer)
        room.addUser(old)

        val joined = newSocket.drained()
        joined.filterIsInstance<Packet.ScreenShares>() shouldBe listOf(Packet.ScreenShares("r", "s", shares))
        joined.filterIsInstance<Packet.ClientVersions>().last().versions shouldBe mapOf("s" to 5, "n" to 5, "o" to 4)
        oldSocket.drained().none { it is Packet.ClientVersions || it is Packet.ScreenShares } shouldBe true

        // The sharer heard of each newcomer's version before its user-connected.
        val heard = sharerSocket.drained()
        val versions = heard.indexOfLast { it is Packet.ClientVersions && "o" in it.versions }
        val connected = heard.indexOfFirst { it is Packet.UserConnected && it.socketId == "o" }
        (versions in 0 until connected) shouldBe true

        room.consumePacket(sharer, Packet.StopScreenShare("r"))
        newSocket.drained().filterIsInstance<Packet.ScreenShares>() shouldBe
            listOf(Packet.ScreenShares("r", "s", emptyList()))
    }

    test("a list over the limits is ignored whole") {
        val four = (1..4).map { ScreenShareInfo("s$it", "Tela $it", "screen") }
        validScreenShares(four) shouldBe null
        validScreenShares(listOf(ScreenShareInfo("a", "x".repeat(41), "screen"))) shouldBe null
        validScreenShares(listOf(ScreenShareInfo("a", "Tela", "tab"))) shouldBe null
        validScreenShares(listOf(ScreenShareInfo("a", "1", "screen"), ScreenShareInfo("a", "2", "screen"))) shouldBe
            null
        validScreenShares(shares) shouldBe shares
    }
})
