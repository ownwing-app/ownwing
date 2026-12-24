package app.ownwing.files.ui

import androidx.compose.ui.graphics.vector.ImageVector
import app.ownwing.files.FilesKind
import app.ownwing.ui.symbols.Sym

/** The one file-type language of Files and the hub's recent files: each kind has a Material Symbol, drawn in the room's colour: folder, image, movie, audio_file, picture_as_pdf, description, table_chart, slideshow, code, folder_zip, draft. */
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
