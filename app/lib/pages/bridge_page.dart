import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:m18c/src/rust/api.dart';

class BridgePage extends StatefulWidget {
  const BridgePage({super.key});

  @override
  State<BridgePage> createState() => _BridgePageState();
}

class _BridgePageState extends State<BridgePage> {
  String? _version;
  String? _greeting;
  String? _echo;
  String? _error;
  DemoProgress? _progress;
  StreamSubscription<DemoProgress>? _progressSub;
  bool _busy = false;

  @override
  void initState() {
    super.initState();
    _loadVersion();
  }

  @override
  void dispose() {
    _progressSub?.cancel();
    super.dispose();
  }

  Future<void> _loadVersion() async {
    try {
      final version = await coreVersion();
      if (!mounted) return;
      setState(() => _version = version);
    } catch (error) {
      if (!mounted) return;
      setState(() => _error = error.toString());
    }
  }

  Future<void> _callGreet() async {
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      final value = await greet(name: 'Flutter');
      if (!mounted) return;
      setState(() => _greeting = value);
    } catch (error) {
      if (!mounted) return;
      setState(() => _error = error.toString());
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _callEcho() async {
    setState(() {
      _busy = true;
      _error = null;
    });
    try {
      final value = await echoAsync(value: 'async round-trip ok');
      if (!mounted) return;
      setState(() => _echo = value);
    } catch (error) {
      if (!mounted) return;
      setState(() => _error = error.toString());
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  Future<void> _triggerError() async {
    setState(() {
      _error = null;
      _busy = true;
    });
    try {
      await failDemo();
    } catch (error) {
      if (!mounted) return;
      setState(() => _error = error.toString());
    } finally {
      if (mounted) setState(() => _busy = false);
    }
  }

  void _startStream() {
    _progressSub?.cancel();
    setState(() => _progress = null);
    _progressSub = demoProgress(total: 8).listen(
      (event) {
        if (!mounted) return;
        setState(() => _progress = event);
      },
      onError: (Object error) {
        if (!mounted) return;
        setState(() => _error = error.toString());
      },
    );
  }

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final scheme = theme.colorScheme;

    return ListView(
      padding: const EdgeInsets.all(24),
      children: [
        Text('Flutter ↔ Rust', style: theme.textTheme.headlineMedium),
        const SizedBox(height: 8),
        Text(
          'Phase 0 integration spike: Dart UI, Rust core. '
          'No platform channel boilerplate, no WebView.',
          style: theme.textTheme.bodyMedium?.copyWith(
            color: scheme.onSurfaceVariant,
          ),
        ),
        const SizedBox(height: 20),
        Card(
          child: Padding(
            padding: const EdgeInsets.all(20),
            child: Row(
              children: [
                Container(
                  width: 56,
                  height: 56,
                  decoration: BoxDecoration(
                    color: _version == null
                        ? scheme.errorContainer
                        : scheme.primaryContainer,
                    borderRadius: BorderRadius.circular(18),
                  ),
                  child: Icon(
                    _version == null ? Icons.link_off : Icons.link,
                    color: _version == null
                        ? scheme.onErrorContainer
                        : scheme.onPrimaryContainer,
                  ),
                ),
                const SizedBox(width: 16),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        _version == null ? 'Rust bridge offline' : 'Rust bridge online',
                        style: theme.textTheme.titleMedium,
                      ),
                      const SizedBox(height: 4),
                      Text(
                        _version == null
                            ? 'Waiting for the shared library…'
                            : 'm18c-core version $_version',
                        style: theme.textTheme.bodySmall?.copyWith(
                          color: scheme.onSurfaceVariant,
                        ),
                      ),
                    ],
                  ),
                ),
                if (_version == null)
                  const SizedBox(
                    width: 22,
                    height: 22,
                    child: CircularProgressIndicator(strokeWidth: 2),
                  ),
              ],
            ),
          ),
        ),
        const SizedBox(height: 16),
        Wrap(
          spacing: 12,
          runSpacing: 12,
          children: [
            FilledButton.icon(
              onPressed: _busy ? null : _callGreet,
              icon: const Icon(Icons.waving_hand_outlined),
              label: const Text('Call Rust'),
            ),
            FilledButton.tonalIcon(
              onPressed: _busy ? null : _callEcho,
              icon: const Icon(Icons.swap_horiz),
              label: const Text('Async echo'),
            ),
            OutlinedButton.icon(
              onPressed: _busy ? null : _triggerError,
              icon: const Icon(Icons.bug_report_outlined),
              label: const Text('Error mapping'),
            ),
            OutlinedButton.icon(
              onPressed: _startStream,
              icon: const Icon(Icons.stream),
              label: const Text('Stream progress'),
            ),
          ],
        ),
        const SizedBox(height: 20),
        if (_greeting != null)
          _ResultTile(
            icon: Icons.reply_outlined,
            label: 'greet()',
            value: _greeting!,
          ),
        if (_echo != null)
          _ResultTile(
            icon: Icons.sync_alt,
            label: 'echoAsync()',
            value: _echo!,
          ),
        if (_error != null)
          Card(
            color: scheme.errorContainer,
            child: ListTile(
              leading: Icon(Icons.error_outline, color: scheme.onErrorContainer),
              title: Text(
                'Bridge error',
                style: TextStyle(color: scheme.onErrorContainer),
              ),
              subtitle: SelectableText(
                _error!,
                style: TextStyle(color: scheme.onErrorContainer),
              ),
            ),
          ),
        if (_progress != null) ...[
          Card(
            child: Padding(
              padding: const EdgeInsets.all(20),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Row(
                    children: [
                      const Icon(Icons.downloading_outlined),
                      const SizedBox(width: 8),
                      Text('Stream event', style: theme.textTheme.titleMedium),
                      const Spacer(),
                      Text('${_progress!.current}/${_progress!.total}'),
                    ],
                  ),
                  const SizedBox(height: 12),
                  LinearProgressIndicator(
                    value: _progress!.total == 0
                        ? 0
                        : _progress!.current / _progress!.total,
                    minHeight: 8,
                    borderRadius: BorderRadius.circular(8),
                  ),
                  const SizedBox(height: 8),
                  Text(
                    _progress!.message,
                    style: theme.textTheme.bodySmall?.copyWith(
                      color: scheme.onSurfaceVariant,
                    ),
                  ),
                ],
              ),
            ),
          ),
        ],
        const SizedBox(height: 24),
        Text(
          'Bridge boundary: commands + lightweight events only. '
          'Images and files will be passed as cache paths.',
          style: theme.textTheme.bodySmall?.copyWith(
            color: scheme.onSurfaceVariant,
          ),
        ),
      ],
    );
  }
}

class _ResultTile extends StatelessWidget {
  const _ResultTile({
    required this.icon,
    required this.label,
    required this.value,
  });

  final IconData icon;
  final String label;
  final String value;

  @override
  Widget build(BuildContext context) {
    return Card(
      child: ListTile(
        leading: Icon(icon),
        title: Text(label),
        subtitle: SelectableText(value),
      ),
    );
  }
}
