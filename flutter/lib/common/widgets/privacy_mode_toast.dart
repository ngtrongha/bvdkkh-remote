// Copyright (c) 2026 Nguyễn Trọng Hà. All rights reserved.
// Project: BVĐKKH - Remote
// Author: Nguyễn Trọng Hà

import 'dart:async';

import 'package:flutter/material.dart';

enum PrivacyModeToastTone {
  active,
  inactive,
  warning,
}

class PrivacyModeToastSpec {
  final String message;
  final PrivacyModeToastTone tone;

  const PrivacyModeToastSpec({
    required this.message,
    required this.tone,
  });
}

PrivacyModeToastSpec? classifyPrivacyModeToast(
  String type,
  String text, {
  required String Function(String) tr,
}) {
  if (type == 'custom-nocancel' && text == 'Enter privacy mode') {
    return PrivacyModeToastSpec(
      message: tr('Enter privacy mode'),
      tone: PrivacyModeToastTone.active,
    );
  }
  if (type == 'custom-nocancel' && text == 'Exit privacy mode') {
    return PrivacyModeToastSpec(
      message: tr('Exit privacy mode'),
      tone: PrivacyModeToastTone.inactive,
    );
  }
  if (text == 'Peer exit' || text == 'Turned off') {
    return PrivacyModeToastSpec(
      message: '${tr('Privacy mode')}: ${tr(text)}',
      tone: PrivacyModeToastTone.warning,
    );
  }
  return null;
}

class PrivacyModeToastBanner extends StatelessWidget {
  final PrivacyModeToastSpec spec;

  const PrivacyModeToastBanner({
    Key? key,
    required this.spec,
  }) : super(key: key);

  Color _dotColor() {
    switch (spec.tone) {
      case PrivacyModeToastTone.active:
        return const Color(0xFF0D9488);
      case PrivacyModeToastTone.inactive:
        return const Color(0xFF94A3B8);
      case PrivacyModeToastTone.warning:
        return const Color(0xFFF59E0B);
    }
  }

  @override
  Widget build(BuildContext context) {
    return TweenAnimationBuilder<double>(
      duration: const Duration(milliseconds: 150),
      curve: Curves.easeOut,
      tween: Tween<double>(begin: 0.0, end: 1.0),
      builder: (context, opacity, child) {
        return Opacity(opacity: opacity, child: child);
      },
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: const Color(0xEB161D27),
          borderRadius: BorderRadius.circular(10),
          border: Border.all(
            color: const Color(0xFF273242),
            width: 1,
          ),
          boxShadow: const [
            BoxShadow(
              color: Color(0x3D000000),
              blurRadius: 12,
              offset: Offset(0, 4),
            ),
          ],
        ),
        child: Padding(
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Container(
                width: 8,
                height: 8,
                decoration: BoxDecoration(
                  color: _dotColor(),
                  shape: BoxShape.circle,
                ),
              ),
              const SizedBox(width: 8),
              Flexible(
                child: Text(
                  spec.message,
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(
                    fontSize: 13,
                    fontWeight: FontWeight.w500,
                    color: Color(0xFFF8FAFC),
                    decoration: TextDecoration.none,
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

OverlayEntry? _activePrivacyToastEntry;
Timer? _activePrivacyToastTimer;

@visibleForTesting
void dismissPrivacyModeToast() {
  _activePrivacyToastTimer?.cancel();
  _activePrivacyToastTimer = null;
  final entry = _activePrivacyToastEntry;
  _activePrivacyToastEntry = null;
  if (entry != null && entry.mounted) {
    entry.remove();
  }
}

void showPrivacyModeToast(
  PrivacyModeToastSpec spec, {
  required OverlayState? overlay,
  Duration duration = const Duration(milliseconds: 2500),
}) {
  if (overlay == null) return;

  dismissPrivacyModeToast();

  final entry = OverlayEntry(
    builder: (context) {
      return IgnorePointer(
        child: SafeArea(
          child: Align(
            alignment: Alignment.bottomCenter,
            child: Padding(
              padding: const EdgeInsets.only(bottom: 32, left: 16, right: 16),
              child: PrivacyModeToastBanner(spec: spec),
            ),
          ),
        ),
      );
    },
  );

  _activePrivacyToastEntry = entry;
  overlay.insert(entry);
  _activePrivacyToastTimer = Timer(duration, dismissPrivacyModeToast);
}
