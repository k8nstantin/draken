package local.draken.phone

import org.junit.Assert.assertEquals
import org.junit.Test

class HearingTest {
    @Test
    fun `held it goes on over a pause and keeps what was said before`() {
        val hearing = Hearing(isFree = false)
        assertEquals(Hears.SoFar("run"), hearing.partly("run"))
        assertEquals(Hears.More, hearing.ended("run the tests"))
        assertEquals(Hears.SoFar("run the tests"), hearing.partly(""))
        assertEquals(Hears.More, hearing.ended(null))
        assertEquals(Hears.SoFar("run the tests and"), hearing.partly("and "))
        hearing.hush()
        assertEquals(Hears.Done("run the tests and commit"), hearing.ended("and commit"))
        assertEquals("nothing comes after the end", Hears.Nothing, hearing.ended("again"))
        assertEquals(Hears.Nothing, hearing.partly("again"))
        assertEquals(Hears.Nothing, hearing.broke())
    }

    @Test
    fun `with free hands the first end of the words is the end`() {
        assertEquals(Hears.Done("next"), Hearing(isFree = true).ended("next"))
        val touched = Hearing(isFree = false)
        touched.free()
        assertEquals(Hears.Done(""), touched.ended(null))
    }

    @Test
    fun `the words understood last count when no end of them comes`() {
        val hearing = Hearing(isFree = false)
        hearing.partly("keep it")
        hearing.hush()
        assertEquals(Hears.Done("keep it"), hearing.ended(null))
    }

    @Test
    fun `a recognition that breaks gives what there was, or says that it cannot`() {
        assertEquals(Hears.Not, Hearing(isFree = false).broke())
        val hearing = Hearing(isFree = false)
        hearing.ended("keep it")
        hearing.partly("under")
        assertEquals(Hears.Done("keep it under"), hearing.broke())
    }

    @Test
    fun `one that ends at once does not begin without end`() {
        val hearing = Hearing(isFree = false)
        val begins = generateSequence { hearing.ended(null) }.takeWhile { it == Hears.More }.count()
        assertEquals(39, begins)
    }
}
