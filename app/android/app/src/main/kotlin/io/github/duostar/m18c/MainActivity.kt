package io.github.duostar.m18c

import android.Manifest
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Build
import androidx.core.app.ActivityCompat
import androidx.core.content.ContextCompat
import io.flutter.embedding.android.FlutterActivity
import io.flutter.embedding.engine.FlutterEngine
import io.flutter.plugin.common.MethodChannel

class MainActivity : FlutterActivity() {
    override fun configureFlutterEngine(flutterEngine: FlutterEngine) {
        super.configureFlutterEngine(flutterEngine)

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
}
