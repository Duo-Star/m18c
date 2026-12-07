import 'dart:async';
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:m18c/src/rust/api.dart';

/// Bridges the Rust download queue to an Android foreground service.
class DownloadService {
  static const _channel = MethodChannel('m18c/download_service');

  static bool _enabled = true;
  static bool _started = false;
  static int _lastActive = -1;
  static int _lastPercent = -1;
  static DateTime _lastSent = DateTime.fromMillisecondsSinceEpoch(0);

  static bool get _isAndroid => !kIsWeb && Platform.isAndroid;

  static Future<void> configure({required bool enabled}) async {
    _enabled = enabled;
    if (!enabled) await _stop();
  }

  static Future<void> sync(List<DownloadJobDto> jobs) async {
    if (!_isAndroid) return;

    final active = jobs
        .where((job) => job.status == 'running' || job.status == 'queued')
        .toList(growable: false);
    if (active.isEmpty) {
      await _stop();
      return;
    }
    if (!_enabled) return;

    var total = 0;
    var downloaded = 0;
    for (final job in active) {
      total += job.total;
      downloaded += job.downloaded;
    }
    final percent = total <= 0
        ? 0
        : ((downloaded / total) * 100).clamp(0, 100).round();
    final now = DateTime.now();

    if (_started &&
        active.length == _lastActive &&
        percent == _lastPercent &&
        now.difference(_lastSent) < const Duration(seconds: 1)) {
      return;
    }
    _lastActive = active.length;
    _lastPercent = percent;
    _lastSent = now;

    final zh = Platform.localeName.toLowerCase().startsWith('zh');
    final text = zh
        ? '${active.length} 个章节下载中 · $percent%'
        : '${active.length} chapter(s) · $percent%';
    final arguments = <String, Object?>{
      'title': 'm18c',
      'text': text,
      'progress': percent,
      'indeterminate': total <= 0,
      'active': active.length,
    };

    try {
      if (_started) {
        await _channel.invokeMethod<void>('update', arguments);
      } else {
        await _channel.invokeMethod<void>('start', arguments);
        _started = true;
      }
    } on PlatformException catch (error) {
      debugPrint('download service failed: $error');
    } on MissingPluginException {
      // Desktop and widget tests do not register the Android channel.
    }
  }

  static Future<void> _stop() async {
    if (!_isAndroid || !_started) return;
    _started = false;
    _lastActive = -1;
    _lastPercent = -1;
    try {
      await _channel.invokeMethod<void>('stop');
    } on PlatformException catch (error) {
      debugPrint('download service stop failed: $error');
    } on MissingPluginException {
      // No Android host.
    }
  }

  /// Ask Android 13+ for notification permission. Call from a foreground
  /// screen before queueing a download.
  static Future<void> ensureNotificationPermission() async {
    if (!_isAndroid) return;
    await _requestPermission();
  }

  static Future<void> _requestPermission() async {
    try {
      await _channel.invokeMethod<void>('requestNotificationPermission');
    } on PlatformException catch (error) {
      debugPrint('notification permission failed: $error');
    } on MissingPluginException {
      // No Android host.
    }
  }
}
