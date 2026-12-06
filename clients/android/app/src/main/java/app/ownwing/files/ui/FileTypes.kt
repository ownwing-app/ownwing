package app.ownwing.files.ui

import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.Stable
import androidx.compose.runtime.remember
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.graphics.vector.ImageVector
import app.ownwing.files.FilesKind
import app.ownwing.ui.symbols.Sym

/**
 * The one file-type language of Files and the hub's recent files, as in Google Drive: each kind has a Material
 * Symbol ([icon]) and a tonal pair ([typeTone]); a folder is the plain folder glyph (or the colour it was given).
 * Rows, grid cells, sheets and the hub all draw from these two.
 */

/** The kind's symbol: folder, image, movie, audio_file, picture_as_pdf, description, table_chart, slideshow, code, folder_zip, draft. */
fun FilesKind.icon(): ImageVector = when (this) {
    FilesKind.FOLDER -> Sym.Folder
    FilesKind.IMAGE -> Sym.Image
    FilesKind.VIDEO -> Sym.Movie
    FilesKind.AUDIO -> Sym.AudioFile
    FilesKind.PDF -> Sym.PictureAsPdf
    FilesKind.DOC -> Sym.Description
    FilesKind.SHEET -> Sym.TableChart
    FilesKind.SLIDES -> Sym.Slideshow
    FilesKind.TEXT -> Sym.Description
    FilesKind.CODE -> Sym.Code
    FilesKind.ARCHIVE -> Sym.FolderZip
    FilesKind.OTHER -> Sym.Draft
}

/** A file type's tile colours: its container and the glyph on it. */
@Stable
class TypeTone(val container: Color, val content: Color)

private fun hsvOf(c: Color): FloatArray = FloatArray(3).also { android.graphics.Color.colorToHSV(c.toArgb(), it) }

/** [c]'s saturation and lightness at [hue], the saturation at least [minSaturation] so a grey scheme still tints. */
private fun turned(c: Color, hue: Float, minSaturation: Float): Color {
    val hsv = hsvOf(c)
    hsv[0] = hue
    hsv[1] = maxOf(hsv[1], minSaturation)
    return Color(android.graphics.Color.HSVToColor(hsv))
}

/**
 * Each kind of file in its own tonal container, derived from the scheme: the secondary container's
 * lightness (and the glyph's from `onSecondaryContainer`) turned to the kind's hue, a folder and an unknown
 * kind neutral, so it follows light, dark and the wallpaper colours.
 */
@Composable
fun typeTone(kind: FilesKind): TypeTone {
    val c = MaterialTheme.colorScheme
    return remember(kind, c.primary, c.secondaryContainer, c.onSecondaryContainer) {
        val hue = when (kind) {
            FilesKind.FOLDER -> null
            FilesKind.IMAGE -> 285f
            FilesKind.VIDEO -> 335f
            FilesKind.AUDIO -> 28f
            FilesKind.PDF -> 8f
            FilesKind.DOC -> 205f
            FilesKind.SHEET -> 140f
            FilesKind.SLIDES -> 20f
            FilesKind.TEXT, FilesKind.CODE -> 172f
            FilesKind.ARCHIVE -> 48f
            FilesKind.OTHER -> null
        }
        if (hue == null) TypeTone(c.secondaryContainer, c.onSecondaryContainer)
        else TypeTone(turned(c.secondaryContainer, hue, 0.28f), turned(c.onSecondaryContainer, hue, 0.7f))
    }
}

/** A folder with its own colour: a soft tint of it for the tile, the colour itself for the glyph. */
@Composable
fun folderTone(color: Color): TypeTone {
    val base = MaterialTheme.colorScheme.surfaceContainerHigh
    return remember(color, base) { TypeTone(lerp(base, color, 0.28f), color) }
}

