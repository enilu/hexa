package com.qimi.vault

import android.app.Application
import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import androidx.activity.compose.setContent
import androidx.compose.material3.MaterialTheme
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createEmptyComposeRule
import androidx.lifecycle.ViewModelProvider
import androidx.test.core.app.ActivityScenario
import androidx.test.platform.app.InstrumentationRegistry
import java.io.File
import java.util.UUID
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import uniffi.vault_ffi.VaultSession

/** Uses only fresh synthetic vaults in a disposable directory, never the app's vault. */
class UnlockScreenTest {
    @get:Rule val compose = createEmptyComposeRule()
    private class TestApplication(context: Context, private val directory: File) : Application() {
        init { attachBaseContext(context) }
        override fun getFilesDir(): File = directory
    }

    private fun withScreen(existing: Boolean, block: (VaultModel, () -> Boolean) -> Unit) {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val directory = File(context.cacheDir, "unlock-ui-${UUID.randomUUID()}").apply { mkdirs() }
        if (existing) {
            val vault = VaultSession(File(directory, "personal.pvault").absolutePath)
            try { vault.create("synthetic unlock UI password 123") } finally { vault.close() }
        }
        val previousLanguage = I18n.selected
        var restored = false
        try {
            ActivityScenario.launch<PatternTestActivity>(Intent(context, PatternTestActivity::class.java)).use { scenario ->
                lateinit var model: VaultModel
                scenario.onActivity { activity ->
                    I18n.setLanguage("en")
                    model = ViewModelProvider(activity, ViewModelProvider.AndroidViewModelFactory(TestApplication(context, directory)))[VaultModel::class.java]
                    activity.setContent { MaterialTheme { UnlockScreen(model) { restored = true } } }
                }
                block(model) { restored }
            }
        } finally {
            InstrumentationRegistry.getInstrumentation().runOnMainSync { I18n.setLanguage(previousLanguage) }
        }
    }

    private fun capture(name: String) {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        val image = compose.onRoot().captureToImage().asAndroidBitmap()
        File(context.filesDir, name).outputStream().use { image.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    @Test fun dailyUnlockLanguageSwitchAndRestoreKeepTheVaultLocked() = withScreen(true) { model, restored ->
        compose.onNodeWithText("Just passwords. Simply secure.").assertIsDisplayed()
        compose.onNodeWithText("Your master password cannot be recovered.").assertDoesNotExist()
        compose.onNodeWithText("Restore from backup").assertDoesNotExist()
        val field = compose.onNodeWithContentDescription("Master password")
        field.performTextInput("fictional wrong password")
        compose.onNodeWithContentDescription("Language").performClick()
        compose.onNodeWithText("日本語").performClick()
        compose.onNodeWithContentDescription(tr("ui_080_master_password")).assertTextContains("fictional wrong password")
        compose.onNodeWithText(tr("ui_unlock")).performClick()
        compose.waitUntil(10000) { !model.busy && model.message.isNotEmpty() }
        compose.runOnIdle { assertTrue(model.screen == Screen.LOCK) }
        capture("unlock-error-ja.png")
        compose.onNodeWithContentDescription(tr("ui_more")).performClick()
        compose.onNodeWithText(tr("ui_restore_backup")).performClick()
        compose.runOnIdle { assertTrue(restored()) }
    }

    @Test fun firstUseShowsOnlyNecessaryWarningAndBusyStateBlocksInput() = withScreen(false) { model, _ ->
        compose.onNodeWithText("Your master password cannot be recovered.").assertIsDisplayed()
        compose.onNodeWithContentDescription("Confirm master password").assertIsDisplayed()
        capture("unlock-create-en.png")
        compose.runOnIdle { model.busy = true }
        compose.onNodeWithContentDescription("Master password · 12+ characters").assertIsNotEnabled()
        compose.onNodeWithContentDescription("More").assertIsNotEnabled()
        compose.runOnIdle { model.busy = false }
    }

    @Test fun existingPatternCanSwitchBackToPassword() = withScreen(true) { model, _ ->
        compose.runOnIdle { model.gestureEnabled = true }
        compose.onNodeWithText("Use master password").assertIsDisplayed().performClick()
        compose.onNodeWithContentDescription("Master password").assertIsDisplayed()
        capture("unlock-existing-en.png")
        compose.onNodeWithText("Use pattern unlock").performClick()
        compose.onNodeWithText("Draw your unlock pattern").assertIsDisplayed()
    }
}
