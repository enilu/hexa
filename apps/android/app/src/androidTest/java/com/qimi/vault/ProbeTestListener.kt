package com.qimi.vault

import androidx.test.platform.app.InstrumentationRegistry
import org.junit.runner.Result
import org.junit.runner.notification.RunListener
import java.io.File

/** Synthetic test result transport for emulator shells that cannot run `am instrument`. */
class ProbeTestListener : RunListener() {
    override fun testRunFinished(result: Result) {
        val text = if (result.wasSuccessful()) "PASS: ${result.runCount} Android instrumentation tests, zero failures\n"
            else "FAIL: ${result.failureCount}/${result.runCount}\n" + result.failures.joinToString("\n") { it.toString() }
        File(InstrumentationRegistry.getInstrumentation().targetContext.filesDir, "gesture-instrumentation-result.txt").writeText(text)
    }
}
