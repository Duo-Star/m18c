import 'package:flutter_test/flutter_test.dart';
import 'package:integration_test/integration_test.dart';
import 'package:m18c/src/rust/api.dart';
import 'package:m18c/src/rust/frb_generated.dart';

void main() {
  IntegrationTestWidgetsFlutterBinding.ensureInitialized();

  setUpAll(() async {
    await RustLib.init();
  });

  test('Rust bridge responds', () async {
    final version = await coreVersion();
    expect(version, isNotEmpty);

    final greeting = await greet(name: 'Flutter');
    expect(greeting, contains('Flutter'));
    expect(greeting, contains(version));

    final echo = await echoAsync(value: 'round-trip');
    expect(echo, 'round-trip');
  });

  test('Rust stream delivers progress', () async {
    final events = await demoProgress(total: 2).toList();
    expect(events, hasLength(3));
    expect(events.first.current, 0);
    expect(events.last.current, 2);
    expect(events.last.message, 'done');
  });

  test('Rust error is mapped to Dart exception', () async {
    var threw = false;
    try {
      await failDemo();
    } catch (_) {
      threw = true;
    }
    expect(threw, isTrue);
  });
}
