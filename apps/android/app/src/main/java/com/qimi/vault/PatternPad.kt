package com.qimi.vault

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.sizeIn
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp

/** Android-style middle-node insertion. Pure logic shared with unit tests. */
internal fun appendPattern(path: List<Int>, point: Int): List<Int> {
    if (point !in 0..8 || point in path) return path
    val result = path.toMutableList()
    path.lastOrNull()?.let { previous ->
        val x = previous % 3 + point % 3
        val y = previous / 3 + point / 3
        if (x % 2 == 0 && y % 2 == 0) {
            val middle = y / 2 * 3 + x / 2
            if (middle != previous && middle != point && middle !in result) result.add(middle)
        }
    }
    result.add(point)
    return result
}

// Hit testing the whole movement segment handles fast swipes without dropping nodes.
internal fun patternSegment(path: List<Int>, start: Offset, end: Offset, side: Float): List<Int> {
    val delta = end - start
    val lengthSquared = delta.x * delta.x + delta.y * delta.y
    val radius = side / 12f
    return (0..8).mapNotNull { point ->
        val center = Offset(side * ((point % 3) + 1) / 4f, side * ((point / 3) + 1) / 4f)
        val t = if (lengthSquared < .001f) 0f else (((center - start).x * delta.x + (center - start).y * delta.y) / lengthSquared).coerceIn(0f, 1f)
        val distance = (center - (start + delta * t)).getDistance()
        if (distance <= radius) point to t else null
    }.sortedBy { it.second }.fold(path) { result, (point, _) -> appendPattern(result, point) }
}

@Composable internal fun PatternPad(enabled: Boolean, reset: Int, modifier: Modifier = Modifier, onPattern: (String) -> Unit) {
    var points by remember(reset) { mutableStateOf<List<Int>>(emptyList()) }
    var finger by remember(reset) { mutableStateOf<Offset?>(null) }
    val submit by rememberUpdatedState(onPattern)
    Canvas(modifier.sizeIn(maxWidth = 320.dp, maxHeight = 320.dp).aspectRatio(1f)
        .semantics { contentDescription = tr("ui_189_3_3_unlock_pattern_connect_at_least_six_di") }
        .pointerInput(enabled, reset) {
            if (!enabled) return@pointerInput
            awaitEachGesture {
                val down = awaitFirstDown(requireUnconsumed = false)
                points = patternSegment(emptyList(), down.position, down.position, size.width.toFloat())
                if (points.isEmpty()) return@awaitEachGesture
                down.consume(); finger = down.position
                var previous = down.position
                var completed = false
                try {
                    while (true) {
                        val event = awaitPointerEvent()
                        if (event.changes.any { it.id != down.id && it.pressed }) break
                        val change = event.changes.firstOrNull { it.id == down.id } ?: break
                        if (change.isConsumed) break
                        points = patternSegment(points, previous, change.position, size.width.toFloat())
                        finger = change.position; previous = change.position; change.consume()
                        if (!change.pressed) { completed = true; break }
                    }
                    if (completed) submit(points.joinToString(""))
                } finally { points = emptyList(); finger = null }
            }
        }) {
        fun center(point: Int) = Offset(size.width * ((point % 3) + 1) / 4f, size.height * ((point / 3) + 1) / 4f)
        val green = Color(0xFF27644E)
        points.zipWithNext().forEach { (a, b) -> drawLine(green.copy(alpha = .65f), center(a), center(b), 5.dp.toPx(), StrokeCap.Round) }
        if (points.isNotEmpty() && finger != null) drawLine(green.copy(alpha = .45f), center(points.last()), finger!!, 5.dp.toPx(), StrokeCap.Round)
        for (point in 0..8) {
            if (point in points) drawCircle(green.copy(alpha = .12f), 22.dp.toPx(), center(point))
            drawCircle(if (point in points) green else Color(0xFFAAB9A2), 7.dp.toPx(), center(point))
        }
    }
}
