import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:m18c/widgets/page_scrubber.dart';

void main() {
  testWidgets('scrubber previews while dragging and seeks on release',
      (tester) async {
    int? seeked;
    int? previewed;
    await tester.pumpWidget(
      MaterialApp(
        home: Scaffold(
          body: PageScrubber(
            value: 10,
            max: 136,
            onSeek: (value) => seeked = value,
            onPreview: (value) => previewed = value,
            onInteractionStart: () {},
            onInteractionEnd: () {},
          ),
        ),
      ),
    );

    final scrubber = find.byKey(const ValueKey('reader-page-scrubber'));
    expect(scrubber, findsOneWidget);

    final rect = tester.getRect(scrubber);
    final gesture = await tester.startGesture(
      Offset(rect.left + rect.width * 0.1, rect.center.dy),
    );
    await tester.pump();
    await gesture.moveTo(
      Offset(rect.left + rect.width * 0.8, rect.center.dy),
    );
    await tester.pump();

    // Preview label follows the finger.
    expect(find.textContaining('/ 137'), findsOneWidget);
    expect(previewed, isNotNull);
    expect(previewed, greaterThan(100));

    await gesture.up();
    await tester.pump();
    expect(seeked, isNotNull);
    expect(seeked, greaterThan(100));
  });
}
