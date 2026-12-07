import 'package:material_ui/material_ui.dart';

/// Compact contextual bar shown while a page is in multi-select mode.
class SelectionBar extends StatelessWidget {
  const SelectionBar({
    super.key,
    required this.count,
    required this.onClose,
    required this.onSelectAll,
    required this.actions,
  });

  final int count;
  final VoidCallback onClose;
  final VoidCallback onSelectAll;
  final List<Widget> actions;

  @override
  Widget build(BuildContext context) {
    final scheme = Theme.of(context).colorScheme;
    return Card(
      color: scheme.secondaryContainer,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(4, 2, 4, 2),
        child: Row(
          children: [
            IconButton(
              tooltip: MaterialLocalizations.of(context).closeButtonTooltip,
              onPressed: onClose,
              icon: const Icon(Icons.close),
            ),
            Expanded(
              child: Text(
                '$count',
                style: Theme.of(context).textTheme.titleMedium
                    ?.copyWith(color: scheme.onSecondaryContainer),
              ),
            ),
            TextButton(
              onPressed: onSelectAll,
              child: Text(
                MaterialLocalizations.of(context).selectAllButtonLabel,
              ),
            ),
            ...actions,
          ],
        ),
      ),
    );
  }
}
