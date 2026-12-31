package local.draken.phone

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class UndoTest {
    @Test
    fun `it can be taken back for four seconds, and goes then`() {
        for (after in listOf(0L, 3_900L, 3_999L)) {
            val undo = Undo()
            assertNull(undo.hold("yes", 100))
            assertNull("not due after $after", undo.due(100 + after))
            assertTrue("back after $after", undo.back(100 + after))
            assertNull("gone after $after", undo.due(9_000))
        }
        val undo = Undo()
        undo.hold("yes", 100)
        assertFalse(undo.back(4_100))
        assertEquals("yes", undo.due(4_100))
        assertNull("only once", undo.due(4_100))
        assertFalse(undo.back(4_101))
    }

    @Test
    fun `a new one sends the one before it, and its time is its own`() {
        val undo = Undo()
        undo.hold("one", 0)
        assertEquals("one", undo.hold("two", 3_000))
        assertNull("the time of the first one", undo.due(4_000))
        assertEquals("two", undo.due(7_000))
    }

    @Test
    fun `out of sight it goes at once, and is not sent again later`() {
        val undo = Undo()
        undo.hold("yes", 0)
        assertEquals("yes", undo.take())
        assertNull(undo.take())
        assertNull(undo.due(4_000))
        assertFalse(undo.back(1))
    }
}
