// Copyright (c) 2026 Nguyễn Trọng Hà. All rights reserved.
// Project: BVĐKKH - Remote
// Author: Nguyễn Trọng Hà

import 'package:flutter/material.dart';
import 'package:flutter_hbb/common/widgets/privacy_mode_toast.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  String identityTr(String key) => key;

  group('classifyPrivacyModeToast', () {
    test('maps enter and exit privacy mode notifications to toast specs', () {
      final enter = classifyPrivacyModeToast(
        'custom-nocancel',
        'Enter privacy mode',
        tr: identityTr,
      );
      expect(enter, isNotNull);
      expect(enter!.message, 'Enter privacy mode');
      expect(enter.tone, PrivacyModeToastTone.active);

      final exit = classifyPrivacyModeToast(
        'custom-nocancel',
        'Exit privacy mode',
        tr: identityTr,
      );
      expect(exit, isNotNull);
      expect(exit!.message, 'Exit privacy mode');
      expect(exit.tone, PrivacyModeToastTone.inactive);
    });

    test('maps peer exit and turned off to warning toast specs', () {
      final peerExit = classifyPrivacyModeToast(
        'custom-error',
        'Peer exit',
        tr: identityTr,
      );
      expect(peerExit, isNotNull);
      expect(peerExit!.message, 'Privacy mode: Peer exit');
      expect(peerExit.tone, PrivacyModeToastTone.warning);

      final turnedOff = classifyPrivacyModeToast(
        'custom-error',
        'Turned off',
        tr: identityTr,
      );
      expect(turnedOff, isNotNull);
      expect(turnedOff!.message, 'Privacy mode: Turned off');
      expect(turnedOff.tone, PrivacyModeToastTone.warning);
    });

    test('keeps failure states as modal dialogs', () {
      for (final text in [
        'Unsupported',
        'Peer denied',
        'Failed',
        'Failed to turn off',
      ]) {
        expect(
          classifyPrivacyModeToast('custom-error', text, tr: identityTr),
          isNull,
        );
      }
    });
  });

  group('showPrivacyModeToast', () {
    tearDown(() {
      dismissPrivacyModeToast();
    });

    testWidgets('displays toast and auto-dismisses after duration',
        (tester) async {
      final overlayKey = GlobalKey<OverlayState>();
      await tester.pumpWidget(
        MaterialApp(
          home: Overlay(key: overlayKey),
        ),
      );

      showPrivacyModeToast(
        const PrivacyModeToastSpec(
          message: 'Vào chế độ riêng tư',
          tone: PrivacyModeToastTone.active,
        ),
        overlay: overlayKey.currentState,
        duration: const Duration(milliseconds: 500),
      );
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 160));

      expect(find.text('Vào chế độ riêng tư'), findsOneWidget);

      await tester.pump(const Duration(milliseconds: 500));
      expect(find.text('Vào chế độ riêng tư'), findsNothing);
    });

    testWidgets('replaces previous toast on rapid toggle', (tester) async {
      final overlayKey = GlobalKey<OverlayState>();
      await tester.pumpWidget(
        MaterialApp(
          home: Overlay(key: overlayKey),
        ),
      );

      showPrivacyModeToast(
        const PrivacyModeToastSpec(
          message: 'Vào chế độ riêng tư',
          tone: PrivacyModeToastTone.active,
        ),
        overlay: overlayKey.currentState,
        duration: const Duration(milliseconds: 2500),
      );
      await tester.pump();

      showPrivacyModeToast(
        const PrivacyModeToastSpec(
          message: 'Thoát chế độ riêng tư',
          tone: PrivacyModeToastTone.inactive,
        ),
        overlay: overlayKey.currentState,
        duration: const Duration(milliseconds: 2500),
      );
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 160));

      expect(find.text('Vào chế độ riêng tư'), findsNothing);
      expect(find.text('Thoát chế độ riêng tư'), findsOneWidget);
      expect(find.byType(PrivacyModeToastBanner), findsOneWidget);

      await tester.pump(const Duration(milliseconds: 2500));
      expect(find.text('Thoát chế độ riêng tư'), findsNothing);
    });

    testWidgets('safely handles widget unmount before timer expires',
        (tester) async {
      final overlayKey = GlobalKey<OverlayState>();
      await tester.pumpWidget(
        MaterialApp(
          home: Overlay(key: overlayKey),
        ),
      );

      showPrivacyModeToast(
        const PrivacyModeToastSpec(
          message: 'Vào chế độ riêng tư',
          tone: PrivacyModeToastTone.active,
        ),
        overlay: overlayKey.currentState,
        duration: const Duration(milliseconds: 500),
      );
      await tester.pump();

      await tester.pumpWidget(const SizedBox.shrink());
      await tester.pump(const Duration(milliseconds: 600));
    });
  });
}
