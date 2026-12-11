package com.qimi.vault

import androidx.test.platform.app.InstrumentationRegistry
import org.junit.Assert.assertTrue
import org.junit.Test

class LocaleIntegrationTest {
    @Test fun resourcesAndPreferencesRemainIndependentOfRecords() {
        assertTrue(runLocaleChecks(InstrumentationRegistry.getInstrumentation().targetContext).startsWith("PASS:"))
    }
}
