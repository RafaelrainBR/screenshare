package screenshare.common

import kotlinx.serialization.SerialName
import kotlinx.serialization.Serializable
import screenshare.common.PacketSide.CLIENT
import screenshare.common.PacketSide.SERVER

enum class PacketSide {
    CLIENT,
    SERVER,
}

@Serializable
sealed class Packet {
    // Client messages
    @Serializable
    @SerialName("join-room")
    data class JoinRoom(
        @SerialName("rid")
        val roomId: String,
        val username: String,
        val clientVersion: Int = 1,
    ) : Packet()

    @Serializable
    @SerialName("send-message")
    data class SendChatMessage(
        @SerialName("rid")
        val roomId: String,
        @SerialName("msg")
        val message: String,
        val clientMessageId: String? = null,
    ) : Packet()

    @Serializable
    @SerialName("list-users")
    data class ListUsers(
        @SerialName("rid")
        val roomId: String,
    ) : Packet()

    @Serializable
    @SerialName("request-media-state")
    data class RequestMediaState(
        @SerialName("rid")
        val roomId: String,
    ) : Packet()

    @Serializable
    @SerialName("send-ice-candidate")
    data class SendIceCandidate(
        @SerialName("rid")
        val roomId: String,
        @SerialName("ice")
        val candidate: String,
        @SerialName("tid")
        val targetId: String,
    ) : Packet()

    @Serializable
    @SerialName("send-description")
    data class SendDescription(
        @SerialName("rid")
        val roomId: String,
        @SerialName("tid")
        val targetId: String,
        val description: Map<String, String>,
    ) : Packet()

    @Serializable
    @SerialName("start-screen-share")
    data class StartScreenShare(
        @SerialName("rid")
        val roomId: String,
    ) : Packet()

    @Serializable
    @SerialName("stop-screen-share")
    data class StopScreenShare(
        @SerialName("rid")
        val roomId: String,
    ) : Packet()

    @Serializable
    @SerialName("send-muted")
    data class SendMuted(
        @SerialName("rid")
        val roomId: String,
    ) : Packet()

    @Serializable
    @SerialName("send-unmuted")
    data class SendUnmuted(
        @SerialName("rid")
        val roomId: String,
    ) : Packet()

    @Serializable
    @SerialName("start-camera-share")
    data class StartCameraShare(
        @SerialName("rid")
        val roomId: String,
    ) : Packet()

    @Serializable
    @SerialName("stop-camera-share")
    data class StopCameraShare(
        @SerialName("rid")
        val roomId: String,
    ) : Packet()

    /** The sharer's encoder limit (a [ShareProblem]; none clears it). Sent only after [ShareQualities] arrived. */
    @Serializable
    @SerialName("send-share-quality")
    data class SendShareQuality(
        @SerialName("rid")
        val roomId: String,
        val problem: String? = null,
    ) : Packet()

    /**
     * Everything this client shares now (at most [ScreenShareInfo.MAX]), replacing the last list; empty when none.
     * Sent only after [ClientVersions] arrived: older servers reject it.
     */
    @Serializable
    @SerialName("send-screen-shares")
    data class SendScreenShares(
        @SerialName("rid")
        val roomId: String,
        val shares: List<ScreenShareInfo>,
    ) : Packet()

    // Server messages
    @Serializable
    @SerialName("user-connected")
    data class UserConnected(
        @SerialName("rid")
        val roomId: String,
        @SerialName("sid")
        val socketId: String,
        val username: String,
    ) : Packet()

    @Serializable
    @SerialName("room-joined")
    data class RoomJoined(
        @SerialName("rid")
        val roomId: String,
        @SerialName("sid")
        val socketId: String,
    ) : Packet()

    /** STUN/TURN servers for this connection; sent after RoomJoined to clientVersion 3+. */
    @Serializable
    @SerialName("ice-servers")
    data class IceServers(
        @SerialName("rid")
        val roomId: String,
        val iceServers: List<IceServer>,
    ) : Packet()

    /**
     * Sent after RoomJoined to clientVersion 4+: each sharer's current limit by socket id. It also tells
     * the client this server relays [SendShareQuality], which older servers reject.
     */
    @Serializable
    @SerialName("share-qualities")
    data class ShareQualities(
        @SerialName("rid")
        val roomId: String,
        val qualities: Map<String, String>,
    ) : Packet()

    /** One sharer's limit changed (none: cleared); to clientVersion 4+ only. */
    @Serializable
    @SerialName("share-quality")
    data class ShareQuality(
        @SerialName("rid")
        val roomId: String,
        @SerialName("sid")
        val socketId: String,
        val problem: String? = null,
    ) : Packet()

    /**
     * Each user's clientVersion by socket id, to clientVersion 5+ on join and whenever someone joins or leaves.
     * A sharer sends its extra screens only to peers of version 5+; older ones decode one screen per person.
     */
    @Serializable
    @SerialName("client-versions")
    data class ClientVersions(
        @SerialName("rid")
        val roomId: String,
        val versions: Map<String, Int>,
    ) : Packet()

    /** One user's [SendScreenShares] list (empty: none); to clientVersion 5+ only, and on join for each sharer. */
    @Serializable
    @SerialName("screen-shares")
    data class ScreenShares(
        @SerialName("rid")
        val roomId: String,
        @SerialName("sid")
        val socketId: String,
        val shares: List<ScreenShareInfo>,
    ) : Packet()

    @Serializable
    @SerialName("user-disconnected")
    data class UserDisconnected(
        @SerialName("rid")
        val roomId: String,
        @SerialName("sid")
        val socketId: String,
        val username: String,
    ) : Packet()

    @Serializable
    @SerialName("chat-message")
    data class ChatMessageReceived(
        @SerialName("rid")
        val roomId: String,
        @SerialName("msg")
        val message: ChatMessage,
    ) : Packet()

    @Serializable
    @SerialName("user-list")
    data class UserList(
        @SerialName("rid")
        val roomId: String,
        @SerialName("users")
        val users: List<SocketUser>,
    ) : Packet()

    @Serializable
    @SerialName("room-media-state")
    data class RoomMediaState(
        @SerialName("rid")
        val roomId: String,
        @SerialName("screenSharers")
        val screenSharers: List<String>,
        @SerialName("cameraSharers")
        val cameraSharers: List<String>,
    ) : Packet()

    @Serializable
    @SerialName("ice-candidate-received")
    data class IceCandidateReceived(
        @SerialName("rid")
        val roomId: String,
        @SerialName("ice")
        val candidate: String,
        @SerialName("sid")
        val senderId: String,
    ) : Packet()

    @Serializable
    @SerialName("description-received")
    data class DescriptionReceived(
        @SerialName("rid")
        val roomId: String,
        @SerialName("sdp")
        val description: Map<String, String>,
        @SerialName("sid")
        val senderId: String,
    ) : Packet()

    @Serializable
    @SerialName("screen-share-started")
    data class ScreenShareStarted(
        @SerialName("rid")
        val roomId: String,
        @SerialName("sid")
        val senderId: String,
    ) : Packet()

    @Serializable
    @SerialName("screen-share-stopped")
    data class ScreenShareStopped(
        @SerialName("rid")
        val roomId: String,
        @SerialName("sid")
        val senderId: String,
    ) : Packet()

    @Serializable
    @SerialName("user-muted")
    data class UserMuted(
        @SerialName("rid")
        val roomId: String,
        @SerialName("sid")
        val socketId: String,
    ) : Packet()

    @Serializable
    @SerialName("user-unmuted")
    data class UserUnmuted(
        @SerialName("rid")
        val roomId: String,
        @SerialName("sid")
        val socketId: String,
    ) : Packet()

    @Serializable
    @SerialName("camera-share-started")
    data class CameraShareStarted(
        @SerialName("rid")
        val roomId: String,
        @SerialName("sid")
        val senderId: String,
    ) : Packet()

    @Serializable
    @SerialName("camera-share-stopped")
    data class CameraShareStopped(
        @SerialName("rid")
        val roomId: String,
        @SerialName("sid")
        val senderId: String,
    ) : Packet()

    fun getSide(): PacketSide =
        when (this) {
            is JoinRoom,
            is SendChatMessage,
            is ListUsers,
            is RequestMediaState,
            is SendIceCandidate,
            is SendDescription,
            is StartScreenShare,
            is StopScreenShare,
            is SendMuted,
            is SendUnmuted,
            is StartCameraShare,
            is StopCameraShare,
            is SendShareQuality,
            is SendScreenShares,
            -> CLIENT

            is RoomJoined,
            is IceServers,
            is UserConnected,
            is UserDisconnected,
            is ChatMessageReceived,
            is UserList,
            is RoomMediaState,
            is IceCandidateReceived,
            is DescriptionReceived,
            is ScreenShareStarted,
            is ScreenShareStopped,
            is UserMuted,
            is UserUnmuted,
            is CameraShareStarted,
            is CameraShareStopped,
            is ShareQualities,
            is ShareQuality,
            is ClientVersions,
            is ScreenShares,
            -> SERVER
        }
}

@Serializable
data class SocketUser(
    val socketId: String,
    val username: String,
    val roomId: String,
    val isMuted: Boolean = true,
)

@Serializable
data class IceServer(
    val urls: List<String>,
    val username: String = "",
    val credential: String = "",
)

/**
 * One of a person's screen shares. [streamId] is the WebRTC stream its video (and audio, if [audio]) arrives on;
 * [label] is "Tela 1" or the app's name, never a window title. [kind] is "screen" or "window".
 */
@Serializable
data class ScreenShareInfo(
    val streamId: String,
    val label: String,
    val kind: String,
    val audio: Boolean = false,
) {
    companion object {
        const val MAX = 3
        const val MAX_LABEL = 40
        const val MAX_STREAM_ID = 64
        val KINDS = setOf("screen", "window")
    }
}

/** First clientVersion that understands several screens per person (client-versions, screen-shares). */
const val MULTI_SCREEN_VERSION = 5

/** What limits a sharer's encoder, as [Packet.SendShareQuality] carries it. */
object ShareProblem {
    const val CPU = "cpu"
    const val BANDWIDTH = "bandwidth"
    val ALL = setOf(CPU, BANDWIDTH)
}
