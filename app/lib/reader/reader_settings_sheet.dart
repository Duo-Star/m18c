import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/settings/settings_copy.dart';
import 'package:m18c/src/rust/api.dart';

Future<void> showReaderSettingsSheet({
  required BuildContext context,
  required ReaderSettingsDto settings,
  required ValueChanged<ReaderSettingsDto> onChanged,
}) {
  return showModalBottomSheet<void>(
    context: context,
    isScrollControlled: true,
    showDragHandle: true,
    builder: (_) =>
        _ReaderSettingsSheet(initial: settings, onChanged: onChanged),
  );
}

class _ReaderSettingsSheet extends StatefulWidget {
  const _ReaderSettingsSheet({required this.initial, required this.onChanged});

  final ReaderSettingsDto initial;
  final ValueChanged<ReaderSettingsDto> onChanged;

  @override
  State<_ReaderSettingsSheet> createState() => _ReaderSettingsSheetState();
}

class _ReaderSettingsSheetState extends State<_ReaderSettingsSheet> {
  late ReaderSettingsDto _value = widget.initial;

  void _update(ReaderSettingsDto next) {
    setState(() => _value = next);
    widget.onChanged(next);
  }

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    return SafeArea(
      child: SingleChildScrollView(
        padding: const EdgeInsets.fromLTRB(20, 0, 20, 24),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text(
              strings.t('Reader settings', '阅读器设置'),
              style: Theme.of(context).textTheme.titleLarge,
            ),
            const SizedBox(height: 18),
            _label(strings.t('Layout', '布局')),
            SegmentedButton<String>(
              segments: [
                ButtonSegment(
                  value: 'auto',
                  label: Text(strings.t('Auto', '自动')),
                ),
                ButtonSegment(
                  value: 'paged',
                  label: Text(strings.t('Paged', '翻页')),
                ),
                ButtonSegment(
                  value: 'vertical',
                  label: Text(strings.t('Scroll', '纵向')),
                ),
              ],
              selected: {_value.mode},
              onSelectionChanged: (selected) =>
                  _update(_value.copyWith(mode: selected.first)),
            ),
            const SizedBox(height: 18),
            _label(strings.t('Background', '背景')),
            SegmentedButton<String>(
              segments: [
                ButtonSegment(
                  value: 'black',
                  label: Text(strings.t('Black', '黑色')),
                ),
                ButtonSegment(
                  value: 'dark',
                  label: Text(strings.t('Dark', '深灰')),
                ),
                ButtonSegment(
                  value: 'white',
                  label: Text(strings.t('White', '白色')),
                ),
              ],
              selected: {_value.background},
              onSelectionChanged: (selected) =>
                  _update(_value.copyWith(background: selected.first)),
            ),
            const SizedBox(height: 18),
            _label(strings.t('Reading direction', '阅读方向')),
            SegmentedButton<String>(
              segments: [
                ButtonSegment(
                  value: 'ltr',
                  label: Text(strings.t('Left to right', '从左到右')),
                ),
                ButtonSegment(
                  value: 'rtl',
                  label: Text(strings.t('Right to left', '从右到左')),
                ),
              ],
              selected: {_value.direction},
              onSelectionChanged: (selected) =>
                  _update(_value.copyWith(direction: selected.first)),
            ),
            const SizedBox(height: 10),
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(strings.t('Tap zones', '点击区域')),
              subtitle: Text(
                strings.t(
                  'Tap the left or right edge to change pages.',
                  '点击左右边缘翻页，中间区域切换工具栏。',
                ),
              ),
              value: _value.tapZones,
              onChanged: (value) => _update(_value.copyWith(tapZones: value)),
            ),
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(strings.t('Double-tap zoom', '双击缩放')),
              subtitle: Text(
                strings.t('Zoom in on the tapped point.', '在双击位置放大。'),
              ),
              value: _value.doubleTapZoom,
              onChanged: (value) =>
                  _update(_value.copyWith(doubleTapZoom: value)),
            ),
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(strings.t('Auto next chapter', '自动下一章')),
              subtitle: Text(
                strings.t(
                  'Continue at the end of a chapter.',
                  '到达章节末尾时自动进入下一章。',
                ),
              ),
              value: _value.autoNext,
              onChanged: (value) => _update(_value.copyWith(autoNext: value)),
            ),
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(strings.t('Page gap', '页面间隙')),
              subtitle: Text(
                strings.t(
                  'Leave a small gap between pages in vertical mode.',
                  '纵向阅读时在页与页之间保留一点空隙。',
                ),
              ),
              value: _value.pageGap,
              onChanged: (value) => _update(_value.copyWith(pageGap: value)),
            ),
            SwitchListTile(
              contentPadding: EdgeInsets.zero,
              title: Text(strings.t('Keep screen on', '屏幕常亮')),
              subtitle: Text(
                strings.t(
                  'Prevent the screen from sleeping while reading.',
                  '阅读时保持屏幕常亮。',
                ),
              ),
              value: _value.keepScreenOn,
              onChanged: (value) =>
                  _update(_value.copyWith(keepScreenOn: value)),
            ),
          ],
        ),
      ),
    );
  }

  Widget _label(String text) => Padding(
    padding: const EdgeInsets.only(bottom: 6),
    child: Text(
      text,
      style: Theme.of(context).textTheme.labelLarge
          ?.copyWith(color: Theme.of(context).colorScheme.onSurfaceVariant),
    ),
  );
}
