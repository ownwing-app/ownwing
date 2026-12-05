package app.ownwing.photos.backup

import android.content.ContentUris
import android.content.Context
import android.net.Uri
import android.os.Build
import android.provider.MediaStore
import app.ownwing.photos.BackupPlanner
import app.ownwing.photos.LocalAsset
import java.io.FileInputStream
import java.security.MessageDigest

/** The camera roll as MediaStore describes it: photos and videos on the phone, newest first. */
class MediaSource(private val context: Context) {
    private val resolver get() = context.contentResolver

    private fun uriOf(kind: LocalAsset.Kind, id: Long): Uri =
        ContentUris.withAppendedId(if (kind == LocalAsset.Kind.VIDEO) MediaStore.Video.Media.EXTERNAL_CONTENT_URI else MediaStore.Images.Media.EXTERNAL_CONTENT_URI, id)

    fun uri(a: LocalAsset): Uri = Uri.parse(a.uri)

    /** Every photo and video, newest first. */
    fun scan(): List<LocalAsset> = (query(LocalAsset.Kind.PHOTO) + query(LocalAsset.Kind.VIDEO)).sortedByDescending { it.created ?: 0L }

    private fun query(kind: LocalAsset.Kind): List<LocalAsset> {
        val base = if (kind == LocalAsset.Kind.VIDEO) MediaStore.Video.Media.EXTERNAL_CONTENT_URI else MediaStore.Images.Media.EXTERNAL_CONTENT_URI
        val cols = buildList {
            add(MediaStore.MediaColumns._ID); add(MediaStore.MediaColumns.DISPLAY_NAME); add(MediaStore.MediaColumns.SIZE)
            add(MediaStore.MediaColumns.DATE_ADDED); add(MediaStore.MediaColumns.DATE_MODIFIED)
            add(MediaStore.MediaColumns.WIDTH); add(MediaStore.MediaColumns.HEIGHT); add(MediaStore.MediaColumns.BUCKET_DISPLAY_NAME)
            add(if (kind == LocalAsset.Kind.VIDEO) MediaStore.Video.Media.DATE_TAKEN else MediaStore.Images.Media.DATE_TAKEN)
            if (Build.VERSION.SDK_INT >= 30) add(MediaStore.MediaColumns.IS_FAVORITE)
        }.toTypedArray()
        val out = mutableListOf<LocalAsset>()
        val prefix = if (kind == LocalAsset.Kind.VIDEO) "vid" else "img"
        resolver.query(base, cols, null, null, "${MediaStore.MediaColumns.DATE_ADDED} DESC")?.use { c ->
            val iId = c.getColumnIndexOrThrow(MediaStore.MediaColumns._ID)
            val iName = c.getColumnIndexOrThrow(MediaStore.MediaColumns.DISPLAY_NAME)
            val iSize = c.getColumnIndexOrThrow(MediaStore.MediaColumns.SIZE)
            val iAdded = c.getColumnIndexOrThrow(MediaStore.MediaColumns.DATE_ADDED)
            val iMod = c.getColumnIndexOrThrow(MediaStore.MediaColumns.DATE_MODIFIED)
            val iW = c.getColumnIndexOrThrow(MediaStore.MediaColumns.WIDTH)
            val iH = c.getColumnIndexOrThrow(MediaStore.MediaColumns.HEIGHT)
            val iBucket = c.getColumnIndexOrThrow(MediaStore.MediaColumns.BUCKET_DISPLAY_NAME)
            val iTaken = c.getColumnIndexOrThrow(cols[8])
            val iFav = if (Build.VERSION.SDK_INT >= 30) c.getColumnIndex(MediaStore.MediaColumns.IS_FAVORITE) else -1
            while (c.moveToNext()) {
                val id = c.getLong(iId)
                val size = c.getLong(iSize)
                val name = c.getString(iName) ?: continue
                if (size <= 0) continue
                val taken = c.getLong(iTaken).takeIf { it > 0 } ?: (c.getLong(iAdded) * 1000)
                out += LocalAsset(
                    key = "$prefix-$id", kind = kind, name = name, size = size, created = taken,
                    modified = c.getLong(iMod) * 1000, folder = c.getString(iBucket) ?: "",
                    favorite = iFav >= 0 && c.getInt(iFav) == 1, width = c.getInt(iW), height = c.getInt(iH),
                    uri = uriOf(kind, id).toString(),
                )
            }
        }
        return out
    }

    /** The place a photo was taken at (EXIF; needs the media-location permission), or null. */
    fun location(a: LocalAsset): Pair<Double, Double>? {
        if (a.kind != LocalAsset.Kind.PHOTO) return null
        return runCatching {
            var uri = uri(a)
            if (Build.VERSION.SDK_INT >= 29) uri = MediaStore.setRequireOriginal(uri)
            resolver.openInputStream(uri)?.use { s ->
                val ll = FloatArray(2)
                if (android.media.ExifInterface(s).getLatLong(ll)) ll[0].toDouble() to ll[1].toDouble() else null
            }
        }.getOrNull()
    }

    /** SHA-256 of the file, streamed. */
    fun sha256(a: LocalAsset): ByteArray {
        val md = MessageDigest.getInstance("SHA-256")
        resolver.openInputStream(uri(a))!!.use { s ->
            val buf = ByteArray(256 * 1024)
            while (true) { val n = s.read(buf); if (n < 0) break; md.update(buf, 0, n) }
        }
        return md.digest()
    }

    /** One chunk: its bytes, read from [offset]. */
    fun read(a: LocalAsset, offset: Long, length: Int): ByteArray {
        resolver.openFileDescriptor(uri(a), "r")!!.use { pfd ->
            FileInputStream(pfd.fileDescriptor).channel.use { ch ->
                ch.position(offset)
                val buf = java.nio.ByteBuffer.allocate(length)
                while (buf.hasRemaining()) if (ch.read(buf) < 0) break
                return buf.array().copyOf(buf.position())
            }
        }
    }

    /** What the phone's capture time and zone say in the library's terms. */
    fun taken(a: LocalAsset): Pair<Long, Int>? = a.created?.let { BackupPlanner.localSeconds(it) }

    /** The folders with photos on this phone and how many: the backup's "Folders to back up". */
    fun folders(): List<Pair<String, Int>> = scan().groupingBy { it.folder }.eachCount().filterKeys { it.isNotEmpty() }.toList().sortedByDescending { it.second }
}
