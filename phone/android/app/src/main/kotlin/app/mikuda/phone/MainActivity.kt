package app.mikuda.phone

import android.app.Activity
import android.content.ContentValues
import android.content.Intent
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.MediaStore
import android.provider.OpenableColumns
import android.webkit.MimeTypeMap
import io.flutter.embedding.android.FlutterFragmentActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel
import java.io.File
import java.io.IOException
import kotlin.concurrent.thread

// The lock of the phone (face, finger or code) asks from a FragmentActivity.
class MainActivity : FlutterFragmentActivity() {
    private val picks = 4107
    private var picked: MethodChannel.Result? = null

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)
        MethodChannel(flutterEngine.dartExecutor.binaryMessenger, "mikuda/files").setMethodCallHandler { call, result ->
            when (call.method) {
                "save" -> beside(result) { save(File(call.argument<String>("path")!!), call.argument<String>("name")!!) }
                "pick" -> pick(result)
                else -> result.notImplemented()
            }
        }
    }

    /** Files can be big: never on the thread that draws. */
    private fun beside(result: MethodChannel.Result, work: () -> Any?) {
        thread {
            val done = runCatching(work)
            runOnUiThread { done.fold({ result.success(it) }, { result.error("files", it.message, null) }) }
        }
    }

    /** Into Downloads, Mikuda. Android gives it a second name if one is there. */
    private fun save(file: File, name: String): String {
        if (Build.VERSION.SDK_INT < Build.VERSION_CODES.Q) { throw IOException("old") }
        val kind = MimeTypeMap.getSingleton().getMimeTypeFromExtension(name.substringAfterLast('.', "").lowercase())
        val about = ContentValues().apply {
            put(MediaStore.Downloads.DISPLAY_NAME, name)
            put(MediaStore.Downloads.MIME_TYPE, kind ?: "application/octet-stream")
            put(MediaStore.Downloads.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS + "/Mikuda")
            put(MediaStore.Downloads.IS_PENDING, 1)
        }
        val place = contentResolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, about) ?: throw IOException("no place")
        try {
            (contentResolver.openOutputStream(place) ?: throw IOException("no place")).use { out -> file.inputStream().use { it.copyTo(out) } }
            contentResolver.update(place, ContentValues().apply { put(MediaStore.Downloads.IS_PENDING, 0) }, null, null)
        } catch (no: Exception) {
            contentResolver.delete(place, null, null)
            throw no
        }
        return about(place).first
    }

    private fun about(place: Uri): Pair<String, Long> {
        contentResolver.query(place, arrayOf(OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE), null, null, null)?.use {
            if (it.moveToFirst()) { return Pair(it.getString(0) ?: "file", if (it.isNull(1)) -1 else it.getLong(1)) }
        }
        return Pair("file", -1)
    }

    /** The user picks one file in Android's own page. Only that one is read. */
    private fun pick(result: MethodChannel.Result) {
        picked?.success(null)
        picked = result
        try {
            @Suppress("DEPRECATION")
            startActivityForResult(Intent(Intent.ACTION_OPEN_DOCUMENT).addCategory(Intent.CATEGORY_OPENABLE).setType("*/*"), picks)
        } catch (no: Exception) {
            picked = null
            result.error("files", no.message, null)
        }
    }

    @Deprecated("Deprecated in Java")
    override fun onActivityResult(requestCode: Int, resultCode: Int, data: Intent?) {
        @Suppress("DEPRECATION")
        super.onActivityResult(requestCode, resultCode, data)
        if (requestCode != picks) { return }
        val result = picked ?: return
        picked = null
        val place = data?.data
        if (resultCode != Activity.RESULT_OK || place == null) { return result.success(null) }
        beside(result) {
            val copy = File.createTempFile("send-", "", cacheDir)
            try {
                (contentResolver.openInputStream(place) ?: throw IOException("gone")).use { from -> copy.outputStream().use { from.copyTo(it) } }
            } catch (no: Exception) {
                copy.delete()
                throw no
            }
            mapOf("path" to copy.path, "name" to about(place).first)
        }
    }
}
