import 'package:flutter/widgets.dart';
import 'package:path_provider/path_provider.dart';
import 'package:m18c/app.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/src/rust/frb_generated.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await RustLib.init();

  final dataDir = await getApplicationSupportDirectory();
  final cacheDir = await getApplicationCacheDirectory();
  await initStorage(dataDir: dataDir.path, cacheDir: cacheDir.path);

  runApp(const M18cApp());
}
