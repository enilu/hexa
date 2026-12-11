package com.qimi.vault

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.MaterialTheme
import android.content.Intent
import androidx.activity.compose.setContent
import androidx.compose.runtime.Composable
import androidx.test.core.app.ActivityScenario
import androidx.test.platform.app.InstrumentationRegistry
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.test.junit4.createEmptyComposeRule
import androidx.compose.ui.test.onNodeWithTag
import androidx.compose.ui.test.performTouchInput
import androidx.compose.ui.unit.dp
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test

class PatternPadTest {
    @get:Rule val compose = createEmptyComposeRule()
    private fun withContent(content: @Composable () -> Unit, block: () -> Unit) {
        val context = InstrumentationRegistry.getInstrumentation().targetContext
        ActivityScenario.launch<PatternTestActivity>(Intent(context, PatternTestActivity::class.java)).use { scenario ->
            scenario.onActivity { it.setContent(content = content) }
            block()
        }
    }
    @Test fun fastSwipeInScrollableScreenAndFreshSecondGesture() {
        val results = mutableListOf<String>()
        withContent({
            MaterialTheme { Column(Modifier.height(500.dp).verticalScroll(rememberScrollState())) {
                PatternPad(true, 0, Modifier.testTag("pattern")) { results.add(it) }
            } }
        }) {
        val pad = compose.onNodeWithTag("pattern")
        pad.performTouchInput {
            down(Offset(width / 4f, height / 4f))
            moveTo(Offset(width * 3f / 4f, height / 4f), 50)
            moveTo(Offset(width * 3f / 4f, height * 3f / 4f), 50)
            moveTo(Offset(width / 4f, height * 3f / 4f), 50)
            up()
        }
        compose.runOnIdle { assertEquals(listOf("0125876"), results) }
        pad.performTouchInput {
            down(Offset(width * 3f / 4f, height * 3f / 4f))
            moveTo(Offset(width / 4f, height / 4f), 50); up()
        }
        compose.runOnIdle { assertEquals(listOf("0125876", "840"), results) }
        }
    }
    @Test fun disabledPadCannotSubmit() {
        var count = 0
        withContent({ PatternPad(false, 0, Modifier.testTag("pattern")) { count++ } }) {
        compose.onNodeWithTag("pattern").performTouchInput {
            down(Offset(width / 4f, height / 4f))
            moveTo(Offset(width * 3f / 4f, height * 3f / 4f), 50); up()
        }
        compose.runOnIdle { assertEquals(0, count) }
        }
    }
}
