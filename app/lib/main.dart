import 'package:flutter/widgets.dart';
import 'package:m18c/app.dart';
import 'package:m18c/src/rust/frb_generated.dart';

Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  await RustLib.init();
  runApp(const M18cApp());
}
