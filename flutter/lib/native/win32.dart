// Copyright (c) 2026 Nguyễn Trọng Hà. All rights reserved.
// Project: BVĐKKH - Remote
// Author: Nguyễn Trọng Hà

import 'dart:convert';
import 'dart:developer' as developer;
import 'dart:ffi' hide Size;
import 'dart:io';
import 'dart:isolate';

import 'package:ffi/ffi.dart';

import 'package:win32/win32.dart' as win32;

final _sendSessionMessage = DynamicLibrary.open('wtsapi32.dll').lookupFunction<
    Int32 Function(IntPtr, Uint32, Pointer<Utf16>, Uint32, Pointer<Utf16>, Uint32,
        Uint32, Uint32, Pointer<Uint32>, Int32),
    int Function(int, int, Pointer<Utf16>, int, Pointer<Utf16>, int, int, int,
        Pointer<Uint32>, int)>('WTSSendMessageW');

/// Shows an account notification on the current Windows desktop.
Future<void> showWindowsDesktopNotification(
  String title,
  String body, {
  required bool sound,
  required bool dark,
}) async {
  final executableDir = File(Platform.resolvedExecutable).parent.path;
  final assets = '$executableDir' r'\data\flutter_assets\assets';
  // Keep a native dialog available on systems that restrict PowerShell.
  try {
    final script =
        await File('$assets\\windows_desktop_notification.ps1').readAsString();
    final logo = '$assets\\logo_${dark ? 'dark' : 'light'}.png';
    final root = Platform.environment['SystemRoot'] ?? r'C:\Windows';
    final result = await Process.run(
      '$root' r'\System32\WindowsPowerShell\v1.0\powershell.exe',
      [
        '-NoProfile',
        '-NonInteractive',
        '-WindowStyle',
        'Hidden',
        '-EncodedCommand',
        base64.encode([
          for (final unit in script.codeUnits) ...[unit & 0xff, unit >> 8],
        ]),
      ],
      environment: {
        'BVDKKH_DESKTOP_NOTIFICATION': base64.encode(utf8.encode(json.encode({
          'title': title,
          'body': body,
          'sound': sound,
          'dark': dark,
          'logo': await File(logo).exists() ? logo : '$assets\\logo.png',
        }))),
      },
    );
    if (result.exitCode == 0) return;
    developer.log('Could not show branded desktop notification',
        error: result.stderr);
  } on ProcessException catch (e) {
    developer.log('Could not start branded desktop notification', error: e);
  } on FileSystemException catch (e) {
    developer.log('Could not load branded desktop notification', error: e);
  }

  final flags =
      win32.MB_TOPMOST | (sound ? win32.MB_ICONASTERISK : win32.MB_OK);
  final caption = title.replaceAll('\u0000', '');
  final text = body.replaceAll('\u0000', '');
  final shown = using((arena) {
    final session = arena<Uint32>();
    if (win32.ProcessIdToSessionId(win32.GetCurrentProcessId(), session) == 0 ||
        session.value == 0) {
      return false;
    }
    return _sendSessionMessage(
          0,
          session.value,
          caption.toNativeUtf16(allocator: arena),
          caption.length * sizeOf<Uint16>(),
          text.toNativeUtf16(allocator: arena),
          text.length * sizeOf<Uint16>(),
          flags,
          30,
          arena<Uint32>(),
          0,
        ) !=
        0;
  });
  if (!shown) {
    await Isolate.run(() {
      using((arena) {
        win32.MessageBox(
          0,
          text.toNativeUtf16(allocator: arena),
          caption.toNativeUtf16(allocator: arena),
          flags,
        );
      });
    });
  }
}

/// Get windows target build number.
///
/// [Note]
/// Please use this function wrapped with `Platform.isWindows`.
int getWindowsTargetBuildNumber_() {
  final rtlGetVersion = DynamicLibrary.open('ntdll.dll').lookupFunction<
      Void Function(Pointer<win32.OSVERSIONINFOEX>),
      void Function(Pointer<win32.OSVERSIONINFOEX>)>('RtlGetVersion');
  final osVersionInfo = _getOSVERSIONINFOEXPointer();
  rtlGetVersion(osVersionInfo);
  int buildNumber = osVersionInfo.ref.dwBuildNumber;
  calloc.free(osVersionInfo);
  return buildNumber;
}

/// Get Windows OS version pointer
///
/// [Note]
/// Please use this function wrapped with `Platform.isWindows`.
Pointer<win32.OSVERSIONINFOEX> _getOSVERSIONINFOEXPointer() {
  final pointer = calloc<win32.OSVERSIONINFOEX>();
  pointer.ref
    ..dwOSVersionInfoSize = sizeOf<win32.OSVERSIONINFOEX>()
    ..dwBuildNumber = 0
    ..dwMajorVersion = 0
    ..dwMinorVersion = 0
    ..dwPlatformId = 0
    ..szCSDVersion = ''
    ..wServicePackMajor = 0
    ..wServicePackMinor = 0
    ..wSuiteMask = 0
    ..wProductType = 0
    ..wReserved = 0;
  return pointer;
}

/// Get CPU processor name on Windows (e.g. "11th Gen Intel(R) Core(TM) i7-11800H @ 2.30GHz")
String getWindowsCpuName() {
  try {
    final res = Process.runSync(
      'reg',
      ['query', r'HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0', '/v', 'ProcessorNameString'],
      runInShell: true,
    );
    if (res.exitCode == 0) {
      for (final line in res.stdout.toString().split('\n')) {
        if (line.contains('REG_SZ')) {
          final parts = line.split('REG_SZ');
          if (parts.length > 1) {
            final name = parts[1].trim().replaceAll(RegExp(r'\s+'), ' ');
            if (name.isNotEmpty) return name;
          }
        }
      }
    }
  } catch (_) {}
  final envId = Platform.environment['PROCESSOR_IDENTIFIER'];
  if (envId != null && envId.trim().isNotEmpty) {
    return envId.trim();
  }
  return '${Platform.numberOfProcessors} nhân CPU';
}

/// Get total physical memory on Windows (e.g. "32 GB")
String getWindowsTotalPhysicalMemory() {
  try {
    final pointer = calloc<win32.MEMORYSTATUSEX>();
    pointer.ref.dwLength = sizeOf<win32.MEMORYSTATUSEX>();
    final result = win32.GlobalMemoryStatusEx(pointer);
    if (result != 0) {
      final totalBytes = pointer.ref.ullTotalPhys;
      calloc.free(pointer);
      final gb = (totalBytes / (1024 * 1024 * 1024)).round();
      return '$gb GB';
    }
    calloc.free(pointer);
  } catch (_) {}
  return '';
}
