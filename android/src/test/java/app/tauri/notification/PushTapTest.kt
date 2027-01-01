package app.tauri.notification

import android.os.Bundle
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class PushTapTest {

    private fun extras(vararg pairs: Pair<String, String>) =
        Bundle().apply { pairs.forEach { (key, value) -> putString(key, value) } }

    @Test
    fun aNotificationShownByFirebaseIsATap() {
        assertTrue(isPushTap(extras("google.message_id" to "0:1", "from" to "1", "event" to "{}")))
    }

    @Test
    fun aPushWithoutDataIsATap() {
        assertTrue(isPushTap(extras("google.message_id" to "0:1")))
    }

    @Test
    fun aLinkFromChromeIsNotATap() {
        assertFalse(isPushTap(extras("com.android.browser.application_id" to "com.android.chrome")))
    }

    @Test
    fun aPlainLaunchIsNotATap() {
        assertFalse(isPushTap(Bundle()))
    }
}
