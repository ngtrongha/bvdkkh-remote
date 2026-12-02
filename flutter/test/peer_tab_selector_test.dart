// Copyright (c) 2026 Nguyễn Trọng Hà. All rights reserved.
// Project: BVĐKKH - Remote
// Author: Nguyễn Trọng Hà

import 'package:flutter/material.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_hbb/common/widgets/peer_category_selector.dart';

List<PeerCategoryOption> _sampleOptions() => const [
      PeerCategoryOption(
        tabIndex: 0,
        label: 'Các phiên gần đây',
        icon: Icons.access_time_filled,
        visible: true,
      ),
      PeerCategoryOption(
        tabIndex: 1,
        label: 'Yêu thích',
        icon: Icons.star,
        visible: true,
      ),
      PeerCategoryOption(
        tabIndex: 2,
        label: 'Đã phát hiện',
        icon: Icons.explore,
        visible: true,
      ),
      PeerCategoryOption(
        tabIndex: 3,
        label: 'Sổ địa chỉ',
        icon: Icons.contacts,
        visible: true,
      ),
      PeerCategoryOption(
        tabIndex: 4,
        label: 'Thiết bị có thể truy cập',
        icon: Icons.devices,
        visible: true,
      ),
    ];

void main() {
  testWidgets(
      'Desktop dropdown selects Address book and Accessible devices without drag-reorder widgets or overflow',
      (tester) async {
    await tester.binding.setSurfaceSize(const Size(320, 240));
    addTearDown(() => tester.binding.setSurfaceSize(null));

    int currentTab = 0;
    final selected = <int>[];
    final options = _sampleOptions();

    await tester.pumpWidget(MaterialApp(
      home: MediaQuery(
        data: const MediaQueryData(textScaler: TextScaler.linear(1.5)),
        child: Scaffold(
          body: StatefulBuilder(
            builder: (context, setState) => Align(
              alignment: Alignment.topLeft,
              child: PeerCategorySelector(
                options: options,
                currentTab: currentTab,
                isMobileLayout: false,
                selectionLocked: false,
                visibilityLocked: false,
                onSelectTab: (t) {
                  selected.add(t);
                  setState(() => currentTab = t);
                },
                onToggleVisible: (_, __) {},
                onReorderVisible: (_, __) {},
              ),
            ),
          ),
        ),
      ),
    ));

    expect(find.byType(ReorderableListView), findsNothing);
    expect(find.byType(ReorderableDragStartListener), findsNothing);
    expect(find.text('Các phiên gần đây'), findsOneWidget);

    await tester.tap(find.text('Các phiên gần đây'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Sổ địa chỉ').last);
    await tester.pumpAndSettle();

    expect(selected, [3]);
    expect(find.text('Sổ địa chỉ'), findsOneWidget);

    await tester.tap(find.text('Sổ địa chỉ'));
    await tester.pumpAndSettle();
    await tester.tap(find.text('Thiết bị có thể truy cập').last);
    await tester.pumpAndSettle();

    expect(selected, [3, 4]);
    expect(find.text('Thiết bị có thể truy cập'), findsOneWidget);
    expect(tester.takeException(), isNull);
  });

  testWidgets('Mobile bottom sheet selects Accessible devices cleanly',
      (tester) async {
    await tester.binding.setSurfaceSize(const Size(360, 640));
    addTearDown(() => tester.binding.setSurfaceSize(null));

    int currentTab = 0;
    final selected = <int>[];
    final options = _sampleOptions();

    await tester.pumpWidget(MaterialApp(
      home: Scaffold(
        body: StatefulBuilder(
          builder: (context, setState) => PeerCategorySelector(
            options: options,
            currentTab: currentTab,
            isMobileLayout: true,
            selectionLocked: false,
            visibilityLocked: false,
            onSelectTab: (t) {
              selected.add(t);
              setState(() => currentTab = t);
            },
            onToggleVisible: (_, __) {},
            onReorderVisible: (_, __) {},
          ),
        ),
      ),
    ));

    await tester.tap(find.text('Các phiên gần đây'));
    await tester.pumpAndSettle();

    expect(find.text('Chọn danh mục'), findsOneWidget);
    expect(find.text('Sổ địa chỉ'), findsOneWidget);
    expect(find.text('Thiết bị có thể truy cập'), findsOneWidget);

    await tester.tap(find.text('Thiết bị có thể truy cập'));
    await tester.pumpAndSettle();

    expect(selected, [4]);
    expect(find.text('Chọn danh mục'), findsNothing);
    expect(find.text('Thiết bị có thể truy cập'), findsOneWidget);
  });

  testWidgets('Customize mode toggles visibility and reorders with Up/Down buttons',
      (tester) async {
    await tester.binding.setSurfaceSize(const Size(400, 720));
    addTearDown(() => tester.binding.setSurfaceSize(null));

    var options = _sampleOptions();
    final toggled = <(int, bool)>[];
    final reordered = <(int, int)>[];

    await tester.pumpWidget(MaterialApp(
      home: Scaffold(
        body: StatefulBuilder(
          builder: (context, setState) => PeerCategorySelector(
            options: options,
            currentTab: 0,
            isMobileLayout: true,
            selectionLocked: false,
            visibilityLocked: false,
            getLatestOptions: () => options,
            onSelectTab: (_) {},
            onToggleVisible: (tabIndex, visible) {
              toggled.add((tabIndex, visible));
              setState(() {
                options = options
                    .map((o) => o.tabIndex == tabIndex
                        ? PeerCategoryOption(
                            tabIndex: o.tabIndex,
                            label: o.label,
                            icon: o.icon,
                            visible: visible,
                          )
                        : o)
                    .toList();
              });
            },
            onReorderVisible: (oldIndex, newIndex) {
              reordered.add((oldIndex, newIndex));
              setState(() {
                var target = newIndex;
                if (oldIndex < target) target -= 1;
                final visibleOpts = options.where((e) => e.visible).toList();
                final moved = visibleOpts[oldIndex];
                final anchor = visibleOpts[target];
                final next = options.toList();
                final fromIdx =
                    next.indexWhere((e) => e.tabIndex == moved.tabIndex);
                final toIdx =
                    next.indexWhere((e) => e.tabIndex == anchor.tabIndex);
                next.removeAt(fromIdx);
                next.insert(toIdx, moved);
                options = next;
              });
            },
          ),
        ),
      ),
    ));

    await tester.tap(find.text('Các phiên gần đây'));
    await tester.pumpAndSettle();

    await tester.tap(find.byIcon(Icons.tune_rounded));
    await tester.pumpAndSettle();

    expect(find.text('Tùy chỉnh danh mục'), findsOneWidget);
    expect(find.byType(Checkbox), findsNWidgets(5));

    // Toggle 'Yêu thích' (index 1) off
    await tester.tap(find.byType(Checkbox).at(1));
    await tester.pumpAndSettle();
    expect(toggled, [(1, false)]);

    // Move 'Sổ địa chỉ' (currently visiblePos 2 after index 1 was hidden) up
    final upButtons = find.byIcon(Icons.arrow_upward_rounded);
    final downButtons = find.byIcon(Icons.arrow_downward_rounded);
    await tester.tap(upButtons.at(3));
    await tester.pumpAndSettle();
    expect(reordered.first, (2, 1));

    // Move 'Các phiên gần đây' (visiblePos 0) down
    await tester.tap(downButtons.at(0));
    await tester.pumpAndSettle();
    expect(reordered.last, (0, 2));
  });
}
