import 'package:dynamic_color/dynamic_color.dart';
import 'package:material_ui/material_ui.dart';
import 'package:m18c/l10n/app_strings.dart';
import 'package:m18c/settings/settings_controller.dart';
import 'package:m18c/settings/settings_copy.dart';
import 'package:m18c/settings/settings_scope.dart';
import 'package:m18c/shell/app_shell.dart';

class M18cApp extends StatelessWidget {
  const M18cApp({super.key, required this.controller});

  final SettingsController controller;

  @override
  Widget build(BuildContext context) {
    return AnimatedBuilder(
      animation: controller,
      builder: (context, _) {
        return DynamicColorBuilder(
          builder: (lightDynamic, darkDynamic) {
            final seed = controller.seedColor;
            final useDynamic = controller.dynamicColor;
            final lightScheme = useDynamic && lightDynamic != null
                ? lightDynamic
                : ColorScheme.fromSeed(
                    seedColor: seed,
                    brightness: Brightness.light,
                  );
            final darkScheme = useDynamic && darkDynamic != null
                ? darkDynamic
                : ColorScheme.fromSeed(
                    seedColor: seed,
                    brightness: Brightness.dark,
                  );

            return SettingsScope(
              controller: controller,
              child: MaterialApp(
                title: 'm18c',
                debugShowCheckedModeBanner: false,
                themeMode: controller.themeMode,
                theme: ThemeData(colorScheme: lightScheme, useMaterial3: true),
                darkTheme: ThemeData(
                  colorScheme: darkScheme,
                  useMaterial3: true,
                ),
                locale: controller.locale,
                supportedLocales: supportedAppLocales,
                localizationsDelegates: const [
                  AppStringsDelegate(),
                  ...GlobalMaterialLocalizations.delegates,
                ],
                home: Builder(
                  builder: (context) {
                    final isDark =
                        Theme.of(context).brightness == Brightness.dark;
                    return AppShell(
                      settingsController: controller,
                      isDark: isDark,
                      onToggleTheme: () {
                        final nextMode = isDark ? 'light' : 'dark';
                        controller.applyLocal(
                          controller.settings.copyWith(
                            ui: controller.settings.ui.copyWith(
                              themeMode: nextMode,
                            ),
                          ),
                        );
                        controller.save().catchError((Object _) {});
                      },
                    );
                  },
                ),
              ),
            );
          },
        );
      },
    );
  }
}
