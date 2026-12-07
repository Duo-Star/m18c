import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/settings/layout_settings.dart';
import 'package:m18c/settings/settings_draft_controller.dart';

class SettingsSection extends StatelessWidget {
  const SettingsSection({
    super.key,
    required this.title,
    required this.icon,
    required this.children,
  });

  final String title;
  final IconData icon;
  final List<Widget> children;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Card(
      margin: const EdgeInsets.only(bottom: 14),
      child: Padding(
        padding: const EdgeInsets.fromLTRB(18, 16, 18, 18),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Icon(icon, size: 20, color: scheme.primary),
                const SizedBox(width: 8),
                Text(title, style: Theme.of(context).textTheme.titleMedium),
              ],
            ),
            const SizedBox(height: 14),
            ...children,
          ],
        ),
      ),
    );
  }
}

class SettingsLabel extends StatelessWidget {
  const SettingsLabel(this.text, {super.key});

  final String text;

  @override
  Widget build(BuildContext context) {
    return Padding(
      padding: const EdgeInsets.only(bottom: 6),
      child: Text(
        text,
        style: Theme.of(context).textTheme.labelLarge
            ?.copyWith(color: Theme.of(context).colorScheme.onSurfaceVariant),
      ),
    );
  }
}

class SettingsSubpage extends StatelessWidget {
  const SettingsSubpage({
    super.key,
    required this.title,
    required this.controller,
    required this.builder,
  });

  final String title;
  final SettingsDraftController controller;

  /// Rebuilt whenever the shared draft changes, so controls reflect edits.
  final List<Widget> Function(BuildContext context) builder;

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    return Scaffold(
      appBar: AppBar(
        title: Text(title),
        actions: [
          SettingsSaveIndicator(controller: controller),
          IconButton(
            tooltip: strings.t('Save now', '立即保存'),
            onPressed: controller.saving ? null : controller.save,
            icon: const Icon(Icons.save_outlined),
          ),
          const SizedBox(width: 4),
        ],
      ),
      body: AnimatedBuilder(
        animation: controller,
        builder: (context, _) => ListView(
          padding: const EdgeInsets.all(16),
          children: [
            if (controller.error != null)
              Card(
                color: Theme.of(context).colorScheme.errorContainer,
                child: Padding(
                  padding: const EdgeInsets.all(14),
                  child: SelectableText(controller.error!),
                ),
              ),
            ...builder(context),
            const SizedBox(height: 32),
          ],
        ),
      ),
    );
  }
}

class SettingsSaveIndicator extends StatelessWidget {
  const SettingsSaveIndicator({super.key, required this.controller});

  final SettingsDraftController controller;

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: controller,
      builder: (context, _) {
        if (controller.saving) {
          return const Padding(
            padding: EdgeInsets.all(12),
            child: SizedBox(
              width: 18,
              height: 18,
              child: CircularProgressIndicator(strokeWidth: 2),
            ),
          );
        }
        return const SizedBox.shrink();
      },
    );
  }
}

class ColumnPickerButton extends StatelessWidget {
  const ColumnPickerButton({
    super.key,
    required this.value,
    required this.onChanged,
  });

  final int value;
  final ValueChanged<int> onChanged;

  @override
  Widget build(BuildContext context) {
    final strings = AppStrings.of(context);
    final max = maxLayoutColumns(context);
    return PopupMenuButton<int>(
      tooltip: strings.t('Columns', '列数'),
      icon: const Icon(Icons.grid_view_outlined),
      onSelected: onChanged,
      itemBuilder: (context) => [
        PopupMenuItem(value: 0, child: Text(strings.t('Auto', '自动'))),
        for (var columns = 1; columns <= 6; columns++)
          PopupMenuItem(
            value: columns,
            enabled: columns <= max,
            child: Text(
              strings.t('$columns column(s)', '$columns 列'),
              style: TextStyle(
                color: columns > max ? Theme.of(context).disabledColor : null,
              ),
            ),
          ),
      ],
    );
  }
}

class SettingsColorDot extends StatelessWidget {
  const SettingsColorDot({
    super.key,
    required this.color,
    required this.selected,
    required this.onTap,
  });

  final Color color;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return InkWell(
      borderRadius: BorderRadius.circular(999),
      onTap: onTap,
      child: Container(
        width: 42,
        height: 42,
        decoration: BoxDecoration(
          shape: BoxShape.circle,
          color: color,
          border: Border.all(
            color: selected ? scheme.onSurface : Colors.transparent,
            width: 3,
          ),
        ),
        child: selected
            ? const Icon(Icons.check, color: Colors.white, size: 20)
            : null,
      ),
    );
  }
}
