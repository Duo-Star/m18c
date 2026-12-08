import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:m18c/src/rust/api.dart';

/// App-wide download queue snapshot shared by the Downloads page and the
/// Android foreground service.
class DownloadMonitor extends ChangeNotifier {
  DownloadMonitor._();

  static final DownloadMonitor instance = DownloadMonitor._();

  StreamSubscription<DownloadEventDto>? _subscription;
  Timer? _reconnect;
  bool _started = false;

  List<DownloadJobDto> _jobs = const [];
  bool _loading = true;
  String? _error;

  List<DownloadJobDto> get jobs => _jobs;
  bool get loading => _loading;
  String? get error => _error;

  int get runningCount => _jobs.where((job) => job.status == 'running').length;
  int get queuedCount => _jobs.where((job) => job.status == 'queued').length;
  int get pausedCount => _jobs.where((job) => job.status == 'paused').length;
  int get failedCount => _jobs.where((job) => job.status == 'failed').length;
  int get activeCount => runningCount + queuedCount;
  int get unfinishedCount => _jobs
      .where(
        (job) =>
            job.status == 'running' ||
            job.status == 'queued' ||
            job.status == 'paused' ||
            job.status == 'failed',
      )
      .length;

  void start() {
    if (_started) return;
    _started = true;
    _connect();
    unawaited(refresh());
  }

  Future<void> refresh() async {
    try {
      final jobs = await listDownloads();
      _jobs = jobs;
      _loading = false;
      _error = null;
      notifyListeners();
    } catch (error) {
      _loading = false;
      _error = error.toString();
      notifyListeners();
    }
  }

  void _connect() {
    _subscription?.cancel();
    _subscription = downloadEvents().listen(
      (event) {
        _jobs = event.jobs;
        _loading = false;
        _error = null;
        notifyListeners();
      },
      onError: (Object error) {
        _error = error.toString();
        _loading = false;
        notifyListeners();
        _scheduleReconnect();
      },
      onDone: _scheduleReconnect,
      cancelOnError: true,
    );
  }

  void _scheduleReconnect() {
    if (!_started) return;
    _reconnect?.cancel();
    _reconnect = Timer(const Duration(seconds: 2), () {
      if (_started) _connect();
    });
  }

  @override
  void dispose() {
    _started = false;
    _reconnect?.cancel();
    _subscription?.cancel();
    super.dispose();
  }
}
