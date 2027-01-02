// What only the phone itself can do: hear, speak, ring, ask for the user's
// face, finger or code, and keep the key. The tests put a pretend one here.
import 'dart:io';

import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';
import 'package:flutter_local_notifications/flutter_local_notifications.dart';
import 'package:flutter_secure_storage/flutter_secure_storage.dart';
import 'package:flutter_tts/flutter_tts.dart';
import 'package:local_auth/local_auth.dart';
import 'package:path_provider/path_provider.dart';
import 'package:speech_to_text/speech_to_text.dart';
import 'package:timezone/timezone.dart' as tz;

abstract class Phone {
  Future<File?> file();
  Future<String?> secret(String name);
  Future<void> keep(String name, String? value);

  /// The user, sure, for this one thing. Null means it cannot be asked.
  Future<bool?> unlock(String why);

  /// Hear until a pause. `said` gets the words so far.
  Future<bool> hear(bool bangla, void Function(String words, bool last) said);
  Future<void> stopHearing();
  Future<void> speak(String text, bool bangla);
  Future<void> quiet();

  /// A folder for files on their way.
  Future<Directory> room();

  /// Into the phone's Downloads. Gives the name it has there.
  Future<String> save(File file, String name);

  /// The user picks one file, or none.
  Future<({File file, String name})?> pick();

  /// How it is with this phone working by itself (WorkService.kt): `on`,
  /// `runs`, `status`, `asks`, `free`, `maker`.
  Future<Map<String, Object?>> workState();

  /// `start`, `again`, `stop`, `forget`, `look`, or `battery`: Android's page
  /// for it. False when it cannot be.
  Future<bool> work(String what);

  /// Only these ring from now on. False when the phone does not allow it.
  Future<bool> ring(List<({DateTime at, String what})> alarms, {bool ask = false});
}

class RealPhone implements Phone {
  final _keys = const FlutterSecureStorage();
  final _ears = SpeechToText();
  final _mouth = FlutterTts();
  final _bells = FlutterLocalNotificationsPlugin();
  bool _bellsReady = false;

  @override
  Future<File?> file() async => File('${(await getApplicationSupportDirectory()).path}/phone.json');

  static const _files = MethodChannel('mikuda/files');
  @override
  Future<Directory> room() => getTemporaryDirectory();
  @override
  Future<String> save(File file, String name) async => (await _files.invokeMethod<String>('save', {'path': file.path, 'name': name}))!;
  @override
  Future<({File file, String name})?> pick() async {
    final got = await _files.invokeMapMethod<String, String>('pick');
    return got == null ? null : (file: File(got['path']!), name: got['name']!);
  }

  static const _work = MethodChannel('mikuda/work');
  @override
  Future<Map<String, Object?>> workState() async => Platform.isAndroid ? await _work.invokeMapMethod<String, Object?>('state') ?? const {} : const {};
  @override
  Future<bool> work(String what) async {
    if (!Platform.isAndroid) {
      return false;
    }
    if (what == 'start') {
      await _bells.resolvePlatformSpecificImplementation<AndroidFlutterLocalNotificationsPlugin>()?.requestNotificationsPermission();
    }
    return await _work.invokeMethod<bool>(what) ?? false;
  }

  @override
  Future<String?> secret(String name) => _keys.read(key: name);

  @override
  Future<void> keep(String name, String? value) => _keys.write(key: name, value: value);

  @override
  Future<bool?> unlock(String why) async {
    final lock = LocalAuthentication();
    try {
      if (!await lock.isDeviceSupported()) {
        return null;
      }
      return await lock.authenticate(localizedReason: why);
    } on LocalAuthException catch (no) {
      return no.code == LocalAuthExceptionCode.noCredentialsSet ? null : false;
    }
  }

  @override
  Future<bool> hear(bool bangla, void Function(String words, bool last) said) async {
    var over = false;
    void end() {
      if (!over) {
        over = true;
        said('', true);
      }
    }

    if (!await _ears.initialize(onError: (_) => end())) {
      return false;
    }
    await _ears.listen(
      onResult: (got) {
        if (!over) {
          over = got.finalResult;
          said(got.recognizedWords, got.finalResult);
        }
      },
      listenOptions: SpeechListenOptions(cancelOnError: true, pauseFor: const Duration(seconds: 3), localeId: bangla ? 'bn_BD' : 'en_US'),
    );
    return true;
  }

  @override
  Future<void> stopHearing() => _ears.stop();

  @override
  Future<void> speak(String text, bool bangla) async {
    await _mouth.setLanguage(bangla ? 'bn-BD' : 'en-US');
    await _mouth.speak(text);
  }

  @override
  Future<void> quiet() async => _mouth.stop();

  @override
  Future<bool> ring(List<({DateTime at, String what})> alarms, {bool ask = false}) async {
    if (!_bellsReady) {
      await _bells.initialize(settings: const InitializationSettings(android: AndroidInitializationSettings('@mipmap/ic_launcher')));
      _bellsReady = true;
    }
    final android = _bells.resolvePlatformSpecificImplementation<AndroidFlutterLocalNotificationsPlugin>();
    if (ask) {
      await android?.requestNotificationsPermission();
      if (await android?.canScheduleExactNotifications() == false) {
        await android?.requestExactAlarmsPermission();
      }
    }
    final exact = await android?.canScheduleExactNotifications() ?? true;
    await _bells.cancelAllPendingNotifications();
    const details = NotificationDetails(
      android: AndroidNotificationDetails('reminders', 'Reminders', channelDescription: 'What you asked to be reminded of', importance: Importance.max, priority: Priority.max, category: AndroidNotificationCategory.alarm, audioAttributesUsage: AudioAttributesUsage.alarm, visibility: NotificationVisibility.private),
    );
    var id = 0;
    for (final one in alarms) {
      await _bells.zonedSchedule(id: id++, title: 'Mikuda', body: one.what, scheduledDate: tz.TZDateTime.from(one.at.toUtc(), tz.UTC), notificationDetails: details, androidScheduleMode: exact ? AndroidScheduleMode.alarmClock : AndroidScheduleMode.inexactAllowWhileIdle);
    }
    return exact && (await android?.areNotificationsEnabled() ?? true);
  }
}

/// For the page that tells the phone's name in the list of devices.
String deviceName() => kIsWeb ? 'Phone' : (Platform.isAndroid ? 'Android phone' : 'Phone');
Future<String?> pasted() async => (await Clipboard.getData(Clipboard.kTextPlain))?.text;
