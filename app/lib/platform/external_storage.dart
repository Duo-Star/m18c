import 'package:flutter/services.dart';

const _channel = MethodChannel('m18c/storage');

class ExternalStorageStatus {
  const ExternalStorageStatus({
    required this.sdkInt,
    required this.requiresAllFiles,
    required this.granted,
    required this.path,
    required this.exists,
    required this.supported,
  });

  final int sdkInt;
  final bool requiresAllFiles;
  final bool granted;
  final String path;
  final bool exists;
  final bool supported;

  factory ExternalStorageStatus.fromMap(Map<Object?, Object?> map) {
    return ExternalStorageStatus(
      sdkInt: map['sdkInt'] as int? ?? 0,
      requiresAllFiles: map['requiresAllFiles'] as bool? ?? false,
      granted: map['granted'] as bool? ?? false,
      path: map['path'] as String? ?? '',
      exists: map['exists'] as bool? ?? false,
      supported: map['supported'] as bool? ?? false,
    );
  }
}

Future<ExternalStorageStatus> getExternalStorageStatus() async {
  final map = await _channel.invokeMapMethod<Object?, Object?>('status');
  if (map == null) {
    return const ExternalStorageStatus(
      sdkInt: 0,
      requiresAllFiles: false,
      granted: false,
      path: '',
      exists: false,
      supported: false,
    );
  }
  return ExternalStorageStatus.fromMap(map);
}

/// Opens the system permission screen. Returns the current state when the
/// platform can answer immediately; on Android 11+ the page re-checks after
/// the user returns from Settings.
Future<bool> requestExternalStorageAccess() async {
  return await _channel.invokeMethod<bool>('requestAccess') ?? false;
}

/// Creates Download/m18c, verifies a small write, and returns the path.
Future<String> prepareExternalStorage() async {
  final map = await _channel.invokeMapMethod<Object?, Object?>('prepare');
  final path = map?['path'] as String?;
  if (path == null || path.isEmpty) {
    throw const ExternalStorageException('could not prepare external storage');
  }
  return path;
}

class ExternalStorageException implements Exception {
  const ExternalStorageException(this.message);

  final String message;

  @override
  String toString() => message;
}
