import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';
import 'package:m18c/pages/placeholder_page.dart';

void main() {
  testWidgets('placeholder page renders title and description', (tester) async {
    await tester.pumpWidget(
      const MaterialApp(
        home: Scaffold(
          body: PlaceholderPage(
            title: 'Search',
            icon: Icons.search,
            description: 'Search comics',
          ),
        ),
      ),
    );

    expect(find.text('Search'), findsOneWidget);
    expect(find.text('Search comics'), findsOneWidget);
  });
}
