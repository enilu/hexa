package com.qimi.vault

import androidx.compose.ui.geometry.Offset
import org.junit.Assert.assertEquals
import org.junit.Test

class PatternPathTest {
    @Test fun skipsInsertMiddleButNeverRepeatVisitedNodes() {
        assertEquals(listOf(0, 1, 2), appendPattern(listOf(0), 2))
        assertEquals(listOf(0, 4, 8), appendPattern(listOf(0), 8))
        assertEquals(listOf(0, 3, 6), appendPattern(listOf(0), 6))
        assertEquals(listOf(4, 0, 8), appendPattern(listOf(4, 0), 8))
        assertEquals(listOf(0, 1, 2), appendPattern(listOf(0, 1, 2), 0))
        assertEquals(listOf(0), appendPattern(listOf(0), 10))
    }
    @Test fun fastSwipesAndNonHitsAreHandled() {
        assertEquals(listOf(0, 1, 2), patternSegment(emptyList(), Offset(100f, 100f), Offset(300f, 100f), 400f))
        assertEquals(listOf(0, 4, 8), patternSegment(emptyList(), Offset(100f, 100f), Offset(300f, 300f), 400f))
        assertEquals(emptyList<Int>(), patternSegment(emptyList(), Offset(0f, 0f), Offset(400f, 0f), 400f))
        assertEquals(listOf(4), patternSegment(emptyList(), Offset(200f, 200f), Offset(200f, 200f), 400f))
    }
}
