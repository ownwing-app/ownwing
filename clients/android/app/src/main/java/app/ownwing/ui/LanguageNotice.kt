package app.ownwing.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.navigationBarsPadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import app.ownwing.core.AppLanguage
import app.ownwing.core.I18n
import app.ownwing.core.KeyValueStore
import app.ownwing.core.LanguageRules
import app.ownwing.core.appLocale
import app.ownwing.core.t
import app.ownwing.ui.symbols.Sym
import java.util.Locale

/** [content] in a language of its own: its direction, and what Material's pickers write their dates in. */
@Composable
fun InLanguage(locale: Locale, content: @Composable () -> Unit) {
    val base = LocalConfiguration.current
    val config = remember(base, locale) { android.content.res.Configuration(base).apply { setLocale(locale) } }
    val dir = if (android.text.TextUtils.getLayoutDirectionFromLocale(locale) == android.view.View.LAYOUT_DIRECTION_RTL) LayoutDirection.Rtl else LayoutDirection.Ltr
    CompositionLocalProvider(LocalConfiguration provides config, LocalLayoutDirection provides dir, content = content)
}

/**
 * [content], and over its foot "Sample Notes isn't in French yet. Showing English." for someone who chose a language it doesn't
 * speak (decision 0024; the web's LanguageNotice.tsx, OwnWingUI's `LanguageNotice`). Closing it keeps it closed on this
 * phone, for that app, until they choose another language. [bottom] keeps it clear of the app's own bar.
 */
@Composable
fun WithLanguageNotice(id: String, app: String, prefs: KeyValueStore, bottom: Dp, speaks: (String) -> Boolean, content: @Composable () -> Unit) {
    val key = "ownwing.language.notice.$id"
    var closed by remember(key) { mutableStateOf(prefs.string(key)) }
    val lacks = LanguageRules.unspoken(I18n.chosen, speaks)
    Box(Modifier.fillMaxSize()) {
        content()
        if (lacks != null && closed != lacks.tag) {
            LanguageNotice(app, lacks, Modifier.align(Alignment.BottomCenter).navigationBarsPadding().padding(start = 16.dp, end = 16.dp, bottom = bottom)) {
                prefs.set(key, lacks.tag)
                closed = lacks.tag
            }
        }
    }
}

@Composable
fun LanguageNotice(app: String, language: AppLanguage, modifier: Modifier = Modifier, close: () -> Unit) {
    val c = MaterialTheme.colorScheme
    // named in the language the sentence is in: English while nobody has translated it
    val sentence = if ("language.notice" in I18n.catalog) appLocale else Locale.ENGLISH
    val name = Locale.forLanguageTag(language.tag).getDisplayName(sentence).ifEmpty { language.name }
    Surface(modifier.widthIn(max = 520.dp), shape = RoundedCornerShape(28.dp), color = c.surfaceContainerHigh, contentColor = c.onSurface, shadowElevation = 3.dp) {
        Row(Modifier.padding(start = 16.dp, end = 4.dp, top = 4.dp, bottom = 4.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(Sym.Language, null, tint = c.onSurfaceVariant)
            Text(
                t("language.notice", "{app} isn’t in {language} yet. Showing English.", mapOf("app" to app, "language" to name)),
                Modifier.weight(1f, fill = false).padding(horizontal = 12.dp), style = MaterialTheme.typography.bodyMedium,
            )
            IconButton(onClick = close) { Icon(Sym.Close, t("language.notice.close", "Dismiss"), tint = c.onSurfaceVariant) }
        }
    }
}
