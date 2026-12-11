package com.qimi.vault

import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import android.os.Bundle
import android.os.SystemClock
import android.view.MotionEvent
import android.view.ViewGroup
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.unit.dp
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.io.File

/** Dedicated non-launcher host for isolated Compose input tests. */
class PatternTestActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (!intent.getBooleanExtra("probe", false)) return
        var enabled by mutableStateOf(true)
        var origin = Offset.Zero
        var side = 0f
        val results = mutableListOf<String>()
        setContent {
            Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
                PatternPad(enabled, 0, Modifier.width(300.dp).onGloballyPositioned { origin = it.positionInRoot(); side = it.size.width.toFloat() }) { results.add(it) }
            }
        }
        lifecycleScope.launch {
            val result = runCatching {
                delay(1000)
                check(side > 0)
                val target = (findViewById<ViewGroup>(android.R.id.content)).getChildAt(0)
                suspend fun draw(points: List<Int>, cancel: Boolean = false) {
                    val down = SystemClock.uptimeMillis()
                    fun send(action: Int, point: Int) {
                        val x = origin.x + side * ((point % 3) + 1) / 4f
                        val y = origin.y + side * ((point / 3) + 1) / 4f
                        val event = MotionEvent.obtain(down, SystemClock.uptimeMillis(), action, x, y, 0)
                        try { target.dispatchTouchEvent(event) } finally { event.recycle() }
                    }
                    send(MotionEvent.ACTION_DOWN, points.first()); delay(60)
                    for (point in points.drop(1)) { send(MotionEvent.ACTION_MOVE, point); delay(60) }
                    send(if (cancel) MotionEvent.ACTION_CANCEL else MotionEvent.ACTION_UP, points.last()); delay(150)
                }
                draw(listOf(0, 2, 8, 6)); check(results == listOf("0125876")) { "fast swipe or scroll interception" }
                draw(listOf(8, 0)); check(results == listOf("0125876", "840")) { "fresh gesture or diagonal insertion" }
                draw(listOf(0, 2, 8), cancel = true); check(results.size == 2) { "cancelled gesture submitted" }
                enabled = false; delay(150)
                draw(listOf(0, 2, 8, 6)); check(results.size == 2) { "disabled pad submitted" }
            }
            File(filesDir, "pattern-touch-result.txt").writeText(if (result.isSuccess)
                "PASS: real Compose pointer dispatch in scroll container, fast swipe, fresh gesture, cancellation, disabled input\n"
                else "FAIL: " + result.exceptionOrNull()?.message + "\n")
            finish()
        }
    }
}
