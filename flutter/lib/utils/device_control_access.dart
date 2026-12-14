// Copyright (c) 2026 Nguyễn Trọng Hà. All rights reserved.
// Project: BVĐKKH - Remote
// Author: Nguyễn Trọng Hà

import 'dart:convert';

import 'package:http/http.dart' as http;

enum DeviceControlStatus {
  allowed,
  denied,
  unauthenticated,
  networkError,
}

class DeviceControlAccessResult {
  final DeviceControlStatus status;
  final String? password;
  final bool autoFillAllowed;
  final String? message;

  const DeviceControlAccessResult({
    required this.status,
    this.password,
    this.autoFillAllowed = true,
    this.message,
  });
}

String _normalizeServerUrl(String server) {
  var normalized = server.trim();
  if (normalized.isEmpty) return '';
  if (!normalized.startsWith('http://') && !normalized.startsWith('https://')) {
    normalized = 'http://$normalized';
  }
  return normalized.replaceAll(RegExp(r'/+$'), '');
}

Future<DeviceControlAccessResult> requestDeviceControlAccess({
  required String id,
  required String server,
  required Map<String, String> headers,
  required Future<http.Response> Function(Uri url,
          {Map<String, String>? headers})
      get,
  Duration timeout = const Duration(milliseconds: 4000),
}) async {
  final cleanId = id.replaceAll(' ', '').trim();
  final baseUrl = _normalizeServerUrl(server);
  if (cleanId.isEmpty || baseUrl.isEmpty) {
    return const DeviceControlAccessResult(
      status: DeviceControlStatus.networkError,
    );
  }

  for (final path in [
    '/api/devices/${Uri.encodeComponent(cleanId)}/control-password',
    '/admin/devices/${Uri.encodeComponent(cleanId)}/control-password',
  ]) {
    try {
      final resp = await get(
        Uri.parse('$baseUrl$path'),
        headers: headers,
      ).timeout(timeout);

      if (resp.statusCode == 404) {
        continue;
      }
      if (resp.statusCode == 401) {
        return const DeviceControlAccessResult(
          status: DeviceControlStatus.unauthenticated,
          message: 'Phiên đăng nhập đã hết hạn. Vui lòng đăng nhập lại!',
        );
      }

      Map<String, dynamic>? parsed;
      try {
        final decoded = jsonDecode(utf8.decode(resp.bodyBytes));
        if (decoded is Map<String, dynamic>) {
          parsed = decoded;
        }
      } catch (_) {}

      final errorMsg = (parsed?['error'] ?? parsed?['message'] ?? '')
          .toString()
          .trim();

      if (resp.statusCode == 403 || parsed?['code'] == 403) {
        return DeviceControlAccessResult(
          status: DeviceControlStatus.denied,
          autoFillAllowed: false,
          message: errorMsg.isNotEmpty
              ? errorMsg
              : 'Bạn chỉ có quyền điều khiển các thiết bị được phân quyền cho tài khoản này!',
        );
      }

      if (resp.statusCode == 200) {
        if (parsed != null && parsed['error'] != null) {
          return DeviceControlAccessResult(
            status: DeviceControlStatus.denied,
            autoFillAllowed: false,
            message: errorMsg.isNotEmpty
                ? errorMsg
                : 'Bạn không có quyền điều khiển thiết bị này!',
          );
        }
        final data = parsed?['data'] ?? parsed;
        if (data is Map) {
          final pwd = data['password']?.toString().trim();
          return DeviceControlAccessResult(
            status: DeviceControlStatus.allowed,
            password: (pwd != null && pwd.isNotEmpty) ? pwd : null,
            autoFillAllowed: data['autoFillAllowed'] != false,
          );
        }
        return const DeviceControlAccessResult(
          status: DeviceControlStatus.allowed,
        );
      }
    } catch (_) {
      return const DeviceControlAccessResult(
        status: DeviceControlStatus.networkError,
      );
    }
  }

  return const DeviceControlAccessResult(
    status: DeviceControlStatus.networkError,
  );
}
