import 'dart:convert';

import 'package:flutter_test/flutter_test.dart';
import 'package:flutter_hbb/common.dart';
import 'package:flutter_hbb/common/hbbs/hbbs.dart';
import 'package:flutter_hbb/generated_bridge.dart';
import 'package:flutter_hbb/models/platform_model.dart';
import 'package:flutter_hbb/utils/device_control_access.dart';
import 'package:get/get.dart';
import 'package:http/http.dart' as http;

class _PermTestBinding extends Fake implements RustdeskImpl {
  @override
  dynamic noSuchMethod(Invocation invocation) {
    switch (invocation.memberName) {
      case #translate:
        return invocation.namedArguments[#name];
      case #mainGetBuildinOption:
      case #mainGetLocalOption:
      case #getLocalFlutterOption:
        return '';
      case #mainSetLocalOption:
        return Future<void>.value();
      case #isOutgoingOnly:
      case #isIncomingOnly:
      case #isDisableSettings:
      case #isDisableAccount:
      case #isDisableAb:
      case #isDisableGroupPanel:
      case #isCustomClient:
        return false;
    }
    return super.noSuchMethod(invocation);
  }
}

void main() {
  test('UserPayload and UserModel parse granular permissions and keep Settings admin-only',
      () async {
    platformFFI.setBindingForTesting(_PermTestBinding());
    isTest = true;
    await initGlobalFFI();
    addTearDown(() {
      gFFI.userModel.userName.value = '';
      gFFI.userModel.isAdmin.value = false;
      gFFI.userModel.isSuperAdmin.value = false;
      gFFI.userModel.permissions.clear();
      isTest = false;
      Get.reset();
    });

    final techWithControl = UserPayload.fromJson({
      'name': 'tech1',
      'display_name': 'Tech One',
      'status': 1,
      'is_admin': false,
      'permissions': ['devices:view', 'devices:control', 'support:manage'],
    });
    expect(techWithControl.isAdmin, isFalse);
    expect(techWithControl.permissions,
        ['devices:view', 'devices:control', 'support:manage']);

    gFFI.userModel.userName.value = techWithControl.name;
    gFFI.userModel.isAdmin.value = techWithControl.isAdmin;
    gFFI.userModel.isSuperAdmin.value = techWithControl.isSuperAdmin;
    gFFI.userModel.permissions.assignAll(techWithControl.permissions);

    expect(gFFI.userModel.canViewDevices, isTrue);
    expect(gFFI.userModel.canControlDevices, isTrue);
    expect(gFFI.userModel.canReceiveSupportTickets, isTrue);
    expect(gFFI.userModel.canAccessSettings, isFalse);

    gFFI.userModel.permissions.assignAll(['devices:view']);
    expect(gFFI.userModel.canViewDevices, isTrue);
    expect(gFFI.userModel.canControlDevices, isFalse);
    expect(gFFI.userModel.canReceiveSupportTickets, isFalse);
  });

  test('requestDeviceControlAccess handles allowed, 403 denied, 401, and network errors',
      () async {
    final allowed = await requestDeviceControlAccess(
      id: '111 222 333',
      server: '172.16.3.28:21114',
      headers: const {'Authorization': 'Bearer tok'},
      get: (uri, {headers}) async {
        expect(uri.toString(),
            'http://172.16.3.28:21114/api/devices/111222333/control-password');
        return http.Response(
          jsonEncode({
            'code': 200,
            'data': {'password': 'secret', 'autoFillAllowed': true},
          }),
          200,
        );
      },
    );
    expect(allowed.status, DeviceControlStatus.allowed);
    expect(allowed.password, 'secret');

    final denied = await requestDeviceControlAccess(
      id: '444555666',
      server: 'http://172.16.3.28:21114',
      headers: const {'Authorization': 'Bearer tok'},
      get: (uri, {headers}) async => http.Response(
        jsonEncode({'code': 403, 'error': 'AccessDenied: Not assigned'}),
        403,
      ),
    );
    expect(denied.status, DeviceControlStatus.denied);
    expect(denied.message, 'AccessDenied: Not assigned');

    final unauth = await requestDeviceControlAccess(
      id: '444555666',
      server: 'http://172.16.3.28:21114',
      headers: const {'Authorization': 'Bearer tok'},
      get: (uri, {headers}) async => http.Response('Unauthorized', 401),
    );
    expect(unauth.status, DeviceControlStatus.unauthenticated);

    final netErr = await requestDeviceControlAccess(
      id: '444555666',
      server: 'http://172.16.3.28:21114',
      headers: const {'Authorization': 'Bearer tok'},
      get: (uri, {headers}) async => throw Exception('offline'),
    );
    expect(netErr.status, DeviceControlStatus.networkError);
  });
}
