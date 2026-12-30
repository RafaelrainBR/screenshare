package services

import kotlin.test.Test
import kotlin.test.assertFalse
import kotlin.test.assertTrue

class CameraSharingTest {
    @Test
    fun phonesGetTheLighterCamera() {
        assertTrue(isPhone("Mozilla/5.0 (Linux; Android 10; K) Chrome/140.0.0.0 Mobile Safari/537.36"))
        assertTrue(isPhone("Mozilla/5.0 (iPhone; CPU iPhone OS 18_5 like Mac OS X) Safari/604.1"))
        assertFalse(isPhone("Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/140.0.0.0 Safari/537.36"))
        assertFalse(isPhone("Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) Safari/605.1.15"))
    }
}
