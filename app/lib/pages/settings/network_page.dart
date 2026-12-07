import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/settings/settings_copy.dart';
import 'package:m18c/settings/settings_draft_controller.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/widgets/settings_widgets.dart';

class NetworkSettingsPage extends StatefulWidget {
  const NetworkSettingsPage({super.key, required this.controller});

  final SettingsDraftController controller;

  @override
  State<NetworkSettingsPage> createState() => _NetworkSettingsPageState();
}

class _NetworkSettingsPageState extends State<NetworkSettingsPage> {
  late final TextEditingController _proxy = TextEditingController(
    text: widget.controller.draft.network.proxyUrl,
  );
  late final TextEditingController _mirrors = TextEditingController(
    text: widget.controller.draft.network.mirrors.join(', '),
  );

  @override
  void dispose() {
    _proxy.dispose();
    _mirrors.dispose();
    super.dispose();
  }

  void _update(NetworkSettingsDto network, {bool immediate = false}) {
    widget.controller.update(
      widget.controller.draft.copyWith(network: network),
      immediate: immediate,
    );
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    return SettingsSubpage(
      title: strings.t('Network', '网络'),
      controller: widget.controller,
      builder: (context) {
        final draft = widget.controller.draft;
        return [
          SettingsSection(
            title: strings.t('Connection', '连接'),
            icon: Icons.lan_outlined,
            children: [
              SettingsLabel(strings.t('Proxy', '代理')),
              SegmentedButton<String>(
                segments: [
                  ButtonSegment(
                    value: 'system',
                    label: Text(strings.t('System', '系统')),
                  ),
                  ButtonSegment(
                    value: 'direct',
                    label: Text(strings.t('Direct', '直连')),
                  ),
                  ButtonSegment(
                    value: 'custom',
                    label: Text(strings.t('Custom', '自定义')),
                  ),
                ],
                selected: {draft.network.proxyMode},
                onSelectionChanged: (selected) =>
                    _update(draft.network.copyWith(proxyMode: selected.first)),
              ),
              if (draft.network.proxyMode == 'custom') ...[
                const SizedBox(height: 12),
                TextField(
                  controller: _proxy,
                  decoration: InputDecoration(
                    labelText: strings.t('Proxy URL', '代理地址'),
                    hintText: 'http://127.0.0.1:7890',
                    border: const OutlineInputBorder(),
                  ),
                  onChanged: (value) =>
                      _update(draft.network.copyWith(proxyUrl: value)),
                ),
              ],
              const SizedBox(height: 18),
              SettingsLabel(strings.t('Mirrors', '线路')),
              SegmentedButton<String>(
                segments: [
                  ButtonSegment(
                    value: 'auto',
                    label: Text(strings.t('Automatic', '自动')),
                  ),
                  ButtonSegment(
                    value: 'custom',
                    label: Text(strings.t('Custom', '自定义')),
                  ),
                ],
                selected: {draft.network.mirrorMode},
                onSelectionChanged: (selected) =>
                    _update(draft.network.copyWith(mirrorMode: selected.first)),
              ),
              if (draft.network.mirrorMode == 'custom') ...[
                const SizedBox(height: 12),
                TextField(
                  controller: _mirrors,
                  minLines: 2,
                  maxLines: 4,
                  decoration: InputDecoration(
                    labelText: strings.t('Mirror hosts', '线路域名'),
                    hintText: 'www.example.com, www.example.net',
                    border: const OutlineInputBorder(),
                  ),
                  onChanged: (value) => _update(
                    draft.network.copyWith(
                      mirrors: value
                          .split(RegExp(r'[\s,]+'))
                          .where((item) => item.trim().isNotEmpty)
                          .toList(),
                    ),
                  ),
                ),
              ],
            ],
          ),
          SettingsSection(
            title: strings.t('Timeout', '超时'),
            icon: Icons.timer_outlined,
            children: [
              SettingsLabel(
                '${strings.t('Request timeout', '请求超时')} · ${draft.network.timeoutSecs}s',
              ),
              Slider(
                value: draft.network.timeoutSecs.toDouble(),
                min: 5,
                max: 60,
                divisions: 11,
                label: '${draft.network.timeoutSecs}s',
                onChanged: (value) =>
                    _update(draft.network.copyWith(timeoutSecs: value.round())),
              ),
              Text(
                strings.t(
                  'Changing network settings rebuilds the HTTP client.',
                  '修改网络设置后会重建 HTTP 客户端。',
                ),
                style: Theme.of(context).textTheme.bodySmall?.copyWith(
                  color: Theme.of(context).colorScheme.onSurfaceVariant,
                ),
              ),
            ],
          ),
        ];
      },
    );
  }
}
