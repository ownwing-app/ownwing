package app.ownwing.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

/** The most steps that can be counted at a glance: a larger amount is a [Meter]. */
const val MaxSteps = 14

/** A counted amount (Reminders' day, a backup) as a row of plain bars: [done] of [total] (up to [MaxSteps]) are filled. */
@Composable
fun Steps(done: Int, total: Int, modifier: Modifier = Modifier, track: Color = MaterialTheme.colorScheme.surface, color: Color = MaterialTheme.colorScheme.primary) {
    Row(modifier.fillMaxWidth().height(10.dp), Arrangement.spacedBy(if (total > 8) 4.dp else 6.dp)) {
        repeat(total) { Box(Modifier.weight(1f).fillMaxHeight().background(if (it < done) color else track, CircleShape)) }
    }
}
