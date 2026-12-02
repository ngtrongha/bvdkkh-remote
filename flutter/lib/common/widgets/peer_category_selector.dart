// Copyright (c) 2026 Nguyễn Trọng Hà. All rights reserved.
// Project: BVĐKKH - Remote
// Author: Nguyễn Trọng Hà

import 'package:flutter/material.dart';

class PeerCategoryOption {
  final int tabIndex;
  final String label;
  final IconData icon;
  final bool visible;

  const PeerCategoryOption({
    required this.tabIndex,
    required this.label,
    required this.icon,
    required this.visible,
  });
}

class PeerCategorySelector extends StatefulWidget {
  final List<PeerCategoryOption> options;
  final int currentTab;
  final bool isMobileLayout;
  final bool selectionLocked;
  final bool visibilityLocked;
  final ValueChanged<int> onSelectTab;
  final void Function(int tabIndex, bool visible) onToggleVisible;
  final void Function(int oldVisibleIndex, int newVisibleIndex) onReorderVisible;
  final List<PeerCategoryOption> Function()? getLatestOptions;
  final Listenable? listenable;
  final String closeLabel;

  const PeerCategorySelector({
    super.key,
    required this.options,
    required this.currentTab,
    required this.isMobileLayout,
    required this.selectionLocked,
    required this.visibilityLocked,
    required this.onSelectTab,
    required this.onToggleVisible,
    required this.onReorderVisible,
    this.getLatestOptions,
    this.listenable,
    this.closeLabel = 'Xong',
  });

  @override
  State<PeerCategorySelector> createState() => _PeerCategorySelectorState();
}

class _PeerCategorySelectorState extends State<PeerCategorySelector> {
  static const int _customizeActionValue = -1;
  static const Color _kAccent = Color(0xFF0D9488);
  static const double _kOuterRadius = 16.0;
  static const double _kControlRadius = 10.0;

  Color _surfaceColor(BuildContext context) =>
      Theme.of(context).brightness == Brightness.dark
          ? const Color(0xFF0F172A)
          : const Color(0xFFFFFFFF);

  Color _cardColor(BuildContext context) =>
      Theme.of(context).brightness == Brightness.dark
          ? const Color(0xFF1E293B)
          : const Color(0xFFFFFFFF);

  Color _hairlineColor(BuildContext context) =>
      Theme.of(context).brightness == Brightness.dark
          ? const Color(0xFF334155)
          : const Color(0xFFE2E8F0);

  Color _primaryTextColor(BuildContext context) =>
      Theme.of(context).brightness == Brightness.dark
          ? const Color(0xFFF8FAFC)
          : const Color(0xFF0F172A);

  Color _mutedTextColor(BuildContext context) =>
      Theme.of(context).brightness == Brightness.dark
          ? const Color(0xFF94A3B8)
          : const Color(0xFF64748B);

  List<PeerCategoryOption> get _currentOptions =>
      widget.getLatestOptions?.call() ?? widget.options;

  PeerCategoryOption? _activeOption(List<PeerCategoryOption> opts) {
    for (final opt in opts) {
      if (opt.visible && opt.tabIndex == widget.currentTab) return opt;
    }
    for (final opt in opts) {
      if (opt.visible) return opt;
    }
    return null;
  }

  @override
  Widget build(BuildContext context) {
    final active = _activeOption(widget.options);
    final hairline = _hairlineColor(context);
    final cardColor = _cardColor(context);
    final primaryText = _primaryTextColor(context);
    final mutedText = _mutedTextColor(context);
    final radius =
        BorderRadius.circular(widget.isMobileLayout ? _kControlRadius : 8);
    final disabled = widget.selectionLocked && widget.visibilityLocked;

    return ConstrainedBox(
      constraints: BoxConstraints(
        maxWidth: widget.isMobileLayout ? 240 : 280,
      ),
      child: Material(
        color: Colors.transparent,
        child: InkWell(
          borderRadius: radius,
          hoverColor: Theme.of(context).hoverColor,
          onTap: disabled
              ? null
              : () => widget.isMobileLayout
                  ? _openMobileSheet(context)
                  : _openDesktopMenu(context),
          child: Container(
            height: widget.isMobileLayout ? 40 : 34,
            padding: EdgeInsets.symmetric(
              horizontal: 12,
              vertical: widget.isMobileLayout ? 8 : 6,
            ),
            decoration: BoxDecoration(
              color: cardColor,
              borderRadius: radius,
              border: Border.all(color: hairline, width: 1),
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Icon(
                  active?.icon ?? Icons.layers_outlined,
                  size: 16,
                  color: _kAccent,
                ),
                const SizedBox(width: 8),
                Flexible(
                  child: Text(
                    active?.label ?? 'Chọn danh mục',
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: TextStyle(
                      fontSize: 13,
                      fontWeight: FontWeight.w600,
                      color: primaryText,
                    ),
                  ),
                ),
                const SizedBox(width: 6),
                Icon(
                  Icons.keyboard_arrow_down_rounded,
                  size: 18,
                  color: mutedText,
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Future<void> _openDesktopMenu(BuildContext triggerContext) async {
    final renderObj = triggerContext.findRenderObject();
    final overlayObj = Overlay.of(triggerContext).context.findRenderObject();
    if (renderObj is! RenderBox || overlayObj is! RenderBox) return;
    final offset = renderObj.localToGlobal(Offset.zero, ancestor: overlayObj);
    final size = renderObj.size;
    final position = RelativeRect.fromLTRB(
      offset.dx,
      offset.dy + size.height + 4,
      overlayObj.size.width - offset.dx - size.width,
      overlayObj.size.height - offset.dy - size.height - 4,
    );

    final visibleOpts = _currentOptions.where((e) => e.visible).toList();
    final primaryText = _primaryTextColor(triggerContext);
    final mutedText = _mutedTextColor(triggerContext);

    final items = <PopupMenuEntry<int>>[
      for (final opt in visibleOpts)
        PopupMenuItem<int>(
          value: opt.tabIndex,
          enabled: !widget.selectionLocked,
          height: 36,
          child: Row(
            children: [
              SizedBox(
                width: 20,
                child: Icon(
                  opt.icon,
                  size: 16,
                  color: opt.tabIndex == widget.currentTab
                      ? _kAccent
                      : mutedText,
                ),
              ),
              const SizedBox(width: 10),
              Expanded(
                child: Text(
                  opt.label,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: TextStyle(
                    fontSize: 13,
                    fontWeight: opt.tabIndex == widget.currentTab
                        ? FontWeight.w600
                        : FontWeight.w500,
                    color: opt.tabIndex == widget.currentTab
                        ? _kAccent
                        : primaryText,
                  ),
                ),
              ),
              if (opt.tabIndex == widget.currentTab) ...[
                const SizedBox(width: 8),
                const Icon(Icons.check_rounded, size: 16, color: _kAccent),
              ],
            ],
          ),
        ),
      if (!widget.visibilityLocked) ...[
        if (visibleOpts.isNotEmpty) const PopupMenuDivider(height: 8),
        PopupMenuItem<int>(
          value: _customizeActionValue,
          height: 36,
          child: Row(
            children: [
              SizedBox(
                width: 20,
                child: Icon(Icons.tune_rounded, size: 16, color: mutedText),
              ),
              const SizedBox(width: 10),
              Expanded(
                child: Text(
                  'Tùy chỉnh danh mục',
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: TextStyle(
                    fontSize: 13,
                    fontWeight: FontWeight.w500,
                    color: primaryText,
                  ),
                ),
              ),
            ],
          ),
        ),
      ],
    ];

    if (items.isEmpty) return;

    final picked = await showMenu<int>(
      context: triggerContext,
      position: position,
      elevation: 8,
      items: items,
    );
    if (!mounted || picked == null) return;
    if (picked == _customizeActionValue) {
      await _openDesktopCustomizeDialog(context);
      return;
    }
    if (!widget.selectionLocked) {
      widget.onSelectTab(picked);
    }
  }

  Future<void> _openDesktopCustomizeDialog(BuildContext hostContext) async {
    await showDialog<void>(
      context: hostContext,
      builder: (dialogCtx) {
        Widget buildContent(StateSetter setDialogState) {
          final opts = _currentOptions;
          return ConstrainedBox(
            constraints: BoxConstraints(
              maxWidth: 360,
              maxHeight: MediaQuery.of(dialogCtx).size.height * 0.65,
            ),
            child: SingleChildScrollView(
              child: Column(
                mainAxisSize: MainAxisSize.min,
                children: _buildCustomizeRows(dialogCtx, opts, setDialogState),
              ),
            ),
          );
        }

        return AlertDialog(
          title: const Text(
            'Tùy chỉnh danh mục',
            style: TextStyle(fontSize: 16, fontWeight: FontWeight.w600),
          ),
          content: StatefulBuilder(
            builder: (ctx, setDialogState) {
              if (widget.listenable != null) {
                return AnimatedBuilder(
                  animation: widget.listenable!,
                  builder: (_, __) => buildContent(setDialogState),
                );
              }
              return buildContent(setDialogState);
            },
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.of(dialogCtx).pop(),
              child: Text(widget.closeLabel),
            ),
          ],
        );
      },
    );
  }

  Future<void> _openMobileSheet(BuildContext triggerContext) async {
    final initialVisible = _currentOptions.where((e) => e.visible).toList();
    var customizing = initialVisible.isEmpty && !widget.visibilityLocked;

    await showModalBottomSheet<void>(
      context: triggerContext,
      backgroundColor: Colors.transparent,
      isScrollControlled: true,
      builder: (sheetCtx) {
        return StatefulBuilder(
          builder: (ctx, setSheetState) {
            Widget buildBody() {
              final opts = _currentOptions;
              final visibleOpts = opts.where((e) => e.visible).toList();
              final surface = _surfaceColor(sheetCtx);
              final hairline = _hairlineColor(sheetCtx);
              final primaryText = _primaryTextColor(sheetCtx);
              final mutedText = _mutedTextColor(sheetCtx);

              return SafeArea(
                top: false,
                child: Container(
                  decoration: BoxDecoration(
                    color: surface,
                    borderRadius: const BorderRadius.vertical(
                      top: Radius.circular(_kOuterRadius),
                    ),
                    border: Border(
                      top: BorderSide(color: hairline, width: 1),
                    ),
                  ),
                  padding: const EdgeInsets.fromLTRB(16, 12, 16, 16),
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Center(
                        child: Container(
                          width: 36,
                          height: 4,
                          decoration: BoxDecoration(
                            color: hairline,
                            borderRadius: BorderRadius.circular(2),
                          ),
                        ),
                      ),
                      const SizedBox(height: 12),
                      Row(
                        children: [
                          Expanded(
                            child: Text(
                              customizing ? 'Tùy chỉnh danh mục' : 'Chọn danh mục',
                              style: TextStyle(
                                fontSize: 16,
                                fontWeight: FontWeight.w600,
                                color: primaryText,
                              ),
                            ),
                          ),
                          if (!widget.visibilityLocked && !customizing)
                            IconButton(
                              tooltip: 'Tùy chỉnh danh mục',
                              onPressed: () {
                                setSheetState(() => customizing = true);
                              },
                              icon: Icon(
                                Icons.tune_rounded,
                                size: 20,
                                color: mutedText,
                              ),
                            ),
                          if (customizing)
                            TextButton(
                              onPressed: () {
                                setSheetState(() => customizing = false);
                              },
                              child: Text(widget.closeLabel),
                            ),
                        ],
                      ),
                      const SizedBox(height: 8),
                      ConstrainedBox(
                        constraints: BoxConstraints(
                          maxHeight: MediaQuery.of(sheetCtx).size.height * 0.65,
                        ),
                        child: SingleChildScrollView(
                          child: Column(
                            mainAxisSize: MainAxisSize.min,
                            crossAxisAlignment: CrossAxisAlignment.stretch,
                            children: [
                              if (customizing)
                                ..._buildCustomizeRows(
                                    sheetCtx, opts, setSheetState)
                              else if (visibleOpts.isEmpty)
                                Padding(
                                  padding:
                                      const EdgeInsets.symmetric(vertical: 16),
                                  child: Text(
                                    'Chưa có danh mục nào được bật',
                                    textAlign: TextAlign.center,
                                    style: TextStyle(
                                        fontSize: 13, color: mutedText),
                                  ),
                                )
                              else
                                ...visibleOpts.map((opt) {
                                  final selected =
                                      opt.tabIndex == widget.currentTab;
                                  return Padding(
                                    padding: const EdgeInsets.only(bottom: 8),
                                    child: Material(
                                      color: Colors.transparent,
                                      child: InkWell(
                                        borderRadius: BorderRadius.circular(
                                            _kControlRadius),
                                        onTap: widget.selectionLocked
                                            ? null
                                            : () {
                                                Navigator.of(sheetCtx).pop();
                                                widget.onSelectTab(opt.tabIndex);
                                              },
                                        child: Container(
                                          constraints: const BoxConstraints(
                                              minHeight: 48),
                                          padding: const EdgeInsets.symmetric(
                                              horizontal: 16, vertical: 12),
                                          decoration: BoxDecoration(
                                            color: selected
                                                ? _kAccent.withOpacity(0.12)
                                                : _cardColor(sheetCtx),
                                            borderRadius: BorderRadius.circular(
                                                _kControlRadius),
                                            border: Border.all(
                                              color: selected
                                                  ? _kAccent.withOpacity(0.35)
                                                  : hairline,
                                              width: 1,
                                            ),
                                          ),
                                          child: Row(
                                            children: [
                                              SizedBox(
                                                width: 24,
                                                child: Icon(
                                                  opt.icon,
                                                  size: 18,
                                                  color: selected
                                                      ? _kAccent
                                                      : mutedText,
                                                ),
                                              ),
                                              const SizedBox(width: 12),
                                              Expanded(
                                                child: Text(
                                                  opt.label,
                                                  maxLines: 1,
                                                  overflow:
                                                      TextOverflow.ellipsis,
                                                  style: TextStyle(
                                                    fontSize: 14,
                                                    fontWeight: selected
                                                        ? FontWeight.w600
                                                        : FontWeight.w500,
                                                    color: selected
                                                        ? _kAccent
                                                        : primaryText,
                                                  ),
                                                ),
                                              ),
                                              if (selected)
                                                const Icon(
                                                  Icons.check_rounded,
                                                  size: 18,
                                                  color: _kAccent,
                                                ),
                                            ],
                                          ),
                                        ),
                                      ),
                                    ),
                                  );
                                }),
                            ],
                          ),
                        ),
                      ),
                    ],
                  ),
                ),
              );
            }

            if (widget.listenable != null) {
              return AnimatedBuilder(
                animation: widget.listenable!,
                builder: (_, __) => buildBody(),
              );
            }
            return buildBody();
          },
        );
      },
    );
  }

  List<Widget> _buildCustomizeRows(
    BuildContext context,
    List<PeerCategoryOption> opts,
    StateSetter setModalState,
  ) {
    final visibleIds =
        opts.where((e) => e.visible).map((e) => e.tabIndex).toList();
    final primaryText = _primaryTextColor(context);
    final mutedText = _mutedTextColor(context);
    final hairline = _hairlineColor(context);

    return opts.map((opt) {
      final visiblePos = visibleIds.indexOf(opt.tabIndex);
      final canMoveUp =
          !widget.visibilityLocked && opt.visible && visiblePos > 0;
      final canMoveDown = !widget.visibilityLocked &&
          opt.visible &&
          visiblePos >= 0 &&
          visiblePos < visibleIds.length - 1;

      return Container(
        constraints: const BoxConstraints(minHeight: 48),
        margin: const EdgeInsets.only(bottom: 4),
        padding: const EdgeInsets.symmetric(horizontal: 4),
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(8),
          border: Border.all(color: hairline.withOpacity(0.6), width: 1),
        ),
        child: Row(
          children: [
            Checkbox(
              value: opt.visible,
              onChanged: widget.visibilityLocked
                  ? null
                  : (v) {
                      if (v == null) return;
                      widget.onToggleVisible(opt.tabIndex, v);
                      setModalState(() {});
                    },
            ),
            SizedBox(
              width: 24,
              child: Icon(
                opt.icon,
                size: 18,
                color: opt.visible ? _kAccent : mutedText,
              ),
            ),
            const SizedBox(width: 8),
            Expanded(
              child: Text(
                opt.label,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: TextStyle(
                  fontSize: 14,
                  fontWeight: FontWeight.w500,
                  color: opt.visible ? primaryText : mutedText,
                ),
              ),
            ),
            IconButton(
              tooltip: 'Di chuyển lên',
              constraints: const BoxConstraints(minWidth: 44, minHeight: 44),
              icon: Icon(
                Icons.arrow_upward_rounded,
                size: 18,
                color: canMoveUp ? primaryText : mutedText.withOpacity(0.35),
              ),
              onPressed: canMoveUp
                  ? () {
                      widget.onReorderVisible(visiblePos, visiblePos - 1);
                      setModalState(() {});
                    }
                  : null,
            ),
            IconButton(
              tooltip: 'Di chuyển xuống',
              constraints: const BoxConstraints(minWidth: 44, minHeight: 44),
              icon: Icon(
                Icons.arrow_downward_rounded,
                size: 18,
                color: canMoveDown ? primaryText : mutedText.withOpacity(0.35),
              ),
              onPressed: canMoveDown
                  ? () {
                      widget.onReorderVisible(visiblePos, visiblePos + 2);
                      setModalState(() {});
                    }
                  : null,
            ),
          ],
        ),
      );
    }).toList();
  }
}
