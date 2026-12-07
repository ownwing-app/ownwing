package app.ownwing

import app.ownwing.core.HomeReturn
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Back to Home from an item Home opened (the iPhone's `ModuleReturnTests` holds the same cases). */
class HomeReturnTest {
    @Test fun closing_the_item_goes_home() {
        // Files: a file over its folder (folder 1 deep, the viewer one more)
        val r = HomeReturn()
        r.open(2)
        assertFalse("the folder is there before the file opens over it", r.moved(1))
        assertFalse("the file", r.moved(2))
        assertFalse("a screen opened from it", r.moved(3))
        assertFalse("back to it", r.moved(2))
        assertTrue("the file closed: Home", r.moved(1))
        assertNull(r.item)
        assertFalse("once", r.moved(0))
    }

    @Test fun an_item_already_on_screen() {
        val r = HomeReturn()
        r.open(1)
        assertFalse(r.moved(1))
        assertTrue(r.moved(0))
    }

    @Test fun opened_from_its_tile() {
        val r = HomeReturn()
        assertFalse(r.moved(2))
        assertFalse(r.moved(0))
        r.open(0)
        assertNull("the module's first screen: nothing to come back from", r.item)
        assertFalse(r.moved(0))
    }

    @Test fun going_on_in_the_module() {
        val r = HomeReturn()
        r.open(1)
        assertFalse(r.moved(1))
        r.clear()
        assertFalse("another tab: back is the module's own", r.moved(0))
    }
}
