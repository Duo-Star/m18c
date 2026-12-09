package io.github.duostar.m18c

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Build
import android.os.Environment
import android.provider.Settings
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel
import java.io.File

class MainActivity : FlutterActivity() {
    private var storagePermissionResult: MethodChannel.Result? = null

    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)

        MethodChannel(
            flutterEngine.dartExecutor.binaryMessenger,
            "m18c/storage",
        ).setMethodCallHandler { call, result ->
            when (call.method) {
                "status" -> result.success(storageStatus())
                "requestAccess" -> requestStorageAccess(result)
                "prepare" -> prepareStorage(result)
                else -> result.notImplemented()
            }
        }

        MethodChannel(
            flutterEngine.dartExecutor.binaryMessenger,
            "m18c/download_service",
        ).setMethodCallHandler { call, result ->
            when (call.method) {
                "start", "update" -> {
                    val start = call.method == "start"
                    val intent = Intent(
                        this,
                        DownloadForegroundService::class.java,
                    ).apply {
                        action = if (start) {
                            DownloadForegroundService.ACTION_START
                        } else {
                            DownloadForegroundService.ACTION_UPDATE
                        }
                        putExtra(
                            DownloadForegroundService.EXTRA_TITLE,
                            call.argument<String>("title") ?: "m18c",
                        )
                        putExtra(
                            DownloadForegroundService.EXTRA_TEXT,
                            call.argument<String>("text").orEmpty(),
                        )
                        putExtra(
                            DownloadForegroundService.EXTRA_PROGRESS,
                            call.argument<Int>("progress") ?: 0,
                        )
                        putExtra(
                            DownloadForegroundService.EXTRA_INDETERMINATE,
                            call.argument<Boolean>("indeterminate") ?: false,
                        )
                    }
                    try {
                        ContextCompat.startForegroundService(this, intent)
                        result.success(null)
                    } catch (error: Exception) {
                        result.error(
                            "foreground_service",
                            error.message,
                            null,
                        )
                    }
                }
                "stop" -> {
                    stopService(
                        Intent(this, DownloadForegroundService::class.java),
                    )
                    result.success(null)
                }
                "requestNotificationPermission" -> {
                    requestNotificationPermission()
                    result.success(null)
                }
                else -> result.notImplemented()
            }
        }
    }

    override fun onRequestPermissionsResult(
        requestCode: Int,
        permissions: Array<out String>,
        grantResults: IntArray,
    ) {
        super.onRequestPermissionsResult(requestCode, permissions, grantResults)
        if (requestCode != STORAGE_PERMISSION_REQUEST) return
        val result = storagePermissionResult ?: return
        storagePermissionResult = null
        result.success(
            grantResults.isNotEmpty() &&
                grantResults[0] == PackageManager.PERMISSION_GRANTED,
        )
    }

    private fun storageStatus(): Map<String, Any> {
        val directory = publicDownloadDir()
        return mapOf(
            "sdkInt" to Build.VERSION.SDK_INT,
            "requiresAllFiles" to (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R),
            "granted" to hasStorageAccess(),
            "path" to directory.absolutePath,
            "exists" to directory.isDirectory,
            "supported" to true,
        )
    }

    private fun requestStorageAccess(result: MethodChannel.Result) {
        if (hasStorageAccess()) {
            result.success(true)
            return
        }

        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            val appSettings = Intent(
                Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                Uri.parse("package:$packageName"),
            )
            try {
                startActivity(appSettings)
            } catch (_: Exception) {
                try {
                    startActivity(
                        Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION),
                    )
                } catch (error: Exception) {
                    result.error("settings_error", error.message, null)
                    return
                }
            }
            result.success(false)
            return
        }

        if (storagePermissionResult != null) {
            result.error("permission_busy", "storage permission request is active", null)
            return
        }
        storagePermissionResult = result
        ActivityCompat.requestPermissions(
            this,
            arrayOf(Manifest.permission.WRITE_EXTERNAL_STORAGE),
            STORAGE_PERMISSION_REQUEST,
        )
    }

    private fun prepareStorage(result: MethodChannel.Result) {
        if (!hasStorageAccess()) {
            result.error("not_granted", "storage permission is not granted", null)
            return
        }
        try {
            val expected = publicDownloadDir().canonicalFile
            if (!expected.isDirectory && !expected.mkdirs()) {
                throw IllegalStateException("cannot create ${expected.absolutePath}")
            }
            val directory = expected.canonicalFile
            if (directory != expected) {
                throw IllegalStateException("unexpected storage path")
            }
            val probe = File(directory, ".m18c-write-test")
            try {
                probe.writeBytes(byteArrayOf(1, 2, 3))
                if (!probe.isFile || probe.length() != 3L) {
                    throw IllegalStateException("storage write test failed")
                }
            } finally {
                probe.delete()
            }
            result.success(mapOf("path" to directory.absolutePath))
        } catch (error: Exception) {
            result.error("storage_error", error.message, null)
        }
    }

    private fun publicDownloadDir(): File = File(
        Environment.getExternalStoragePublicDirectory(
            Environment.DIRECTORY_DOWNLOADS,
        ),
        "m18c",
    )

    private fun hasStorageAccess(): Boolean {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.R) {
            return Environment.isExternalStorageManager()
        }
        return ContextCompat.checkSelfPermission(
            this,
            Manifest.permission.WRITE_EXTERNAL_STORAGE,
        ) == PackageManager.PERMISSION_GRANTED
    }

    private fun requestNotificationPermission() {
        if (
            Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU &&
            ContextCompat.checkSelfPermission(
                this,
                Manifest.permission.POST_NOTIFICATIONS,
            ) != PackageManager.PERMISSION_GRANTED
        ) {
            ActivityCompat.requestPermissions(
                this,
                arrayOf(Manifest.permission.POST_NOTIFICATIONS),
                1001,
            )
        }
    }

    companion object {
        private const val STORAGE_PERMISSION_REQUEST = 1002
    }
}
