// The one thing the screens look at: the store, the cloud and the phone.
import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'package:flutter/widgets.dart';

import 'brain.dart';
import 'cloud.dart';
import 'files.dart';
import 'mind.dart';
import 'look.dart';
import 'phone.dart';
import 'store.dart';
import 'when.dart';
import 'words.dart';

class App extends ChangeNotifier with WidgetsBindingObserver {
  App(this.phone, {this.send = internet, this.door = openLine, this.think = askAi, DateTime Function()? clock}) : clock = clock ?? DateTime.now;
  final Phone phone;
  final Send send;
  final Door door;
  final Think think;
  final DateTime Function() clock;
  Store store = Store(null);
  Cloud? cloud;
  bool ready = false;
  bool offline = false;
  bool rings = true;
  bool hearing = false;
  String heard = '';
  String note = '';
  Timer? _timer;
  bool _front = true;

  bool _unlocks = false;

  /// The answers of these jobs are spoken: they were asked by voice.
  final Set<String> _aloud = {};

  bool get linked => cloud != null;
  /// The look at the computer's screen, while its page is open.
  Look? looking;

  /// The files of a computer, while their page is open.
  Files? files;

  /// The user's computers, the one that does jobs first at the top.
  List<Json> get computers => ((cloud?.now['computers'] as List?) ?? const []).cast<Json>();
  /// The same for the list. A cloud with an older program knows only one.
  List<Json> get devices => computers.isNotEmpty || !linked
      ? computers
      : [
          {'id': 'pc', 'name': t('My computer'), 'kind': 'computer', 'on': pcOn}
        ];
  bool get pcOn => cloud?.now['pc'] == true;
  List<String> get ais => ((cloud?.now['ais'] as List?) ?? const []).cast<String>();
  bool get speaks => store.settings['speak'] != false;

  Future<void> open() async {
    store = await Store.open(await phone.file());
    final language = store.settings['bangla'];
    banglaOn = language is bool ? language : WidgetsBinding.instance.platformDispatcher.locale.languageCode == 'bn';
    final address = store.settings['cloud'];
    final key = await phone.secret('key');
    if (address is String && key != null) {
      cloud = Cloud(store, address, key, send: send);
    }
    ready = true;
    WidgetsBinding.instance.addObserver(this);
    notifyListeners();
    unawaited(_alarms());
    unawaited(look());
    await _openWork();
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    _front = state == AppLifecycleState.resumed;
    if (_front) {
      unawaited(look());
    } else {
      _timer?.cancel();
      // The phone's own page for the code comes before this one.
      if (state != AppLifecycleState.inactive && !_unlocks) {
        looking?.end('');
        files?.shut();
      }
      unawaited(phone.quiet());
    }
  }

  @override
  void dispose() {
    _timer?.cancel();
    looking?.end('');
    closeFiles();
    WidgetsBinding.instance.removeObserver(this);
    super.dispose();
  }

  /// One round with the cloud, and the next one after a while: soon when
  /// something is on its way.
  Future<void> look() async {
    _timer?.cancel();
    final cloud = this.cloud;
    if (cloud == null) {
      return;
    }
    try {
      await cloud.sync();
      offline = false;
      _speakNew();
      await _alarms();
      await _moved();
    } on Unlinked {
      await _gone();
      say(t('This phone was unlinked on your computer.'));
      return;
    } on Refused catch (no) {
      say(no.why);
    } catch (_) {
      offline = true;
    }
    notifyListeners();
    if (_front && identical(cloud, this.cloud)) {
      final busy = store.all('job').any((one) => one['mine'] != false && ['open', 'going'].contains(one['state']) && one['kind'] != 'pc');
      _timer?.cancel();
      _timer = Timer(Duration(seconds: busy ? 3 : 12), look);
    }
  }

  void _speakNew() {
    for (final id in _aloud.toList()) {
      final job = store.items['job $id'];
      if (job == null || ['done', 'failed', 'stopped'].contains(job['state'])) {
        _aloud.remove(id);
        final text = (job?['state'] == 'done' ? job!['result'] : job?['why']) as String? ?? '';
        if (text.isNotEmpty) {
          _speak(text);
        }
      }
    }
  }

  void _speak(String text) {
    if (!speaks || !_front) {
      return;
    }
    // Only the first part: a whole post is not read aloud.
    final short = text.split('\n\n').first;
    unawaited(phone.speak(short.length > 500 ? short.substring(0, 500) : short, isBangla(short)));
  }

  Future<void> _alarms({bool ask = false}) async {
    try {
      rings = await phone.ring(store.alarms(clock()), ask: ask);
    } catch (_) {
      rings = false;
    }
    notifyListeners();
  }

  Future<void> allowRinging() => _alarms(ask: true);

  void say(String text) {
    note = text;
    notifyListeners();
  }

  Future<void> _changed() async {
    notifyListeners();
    await store.save();
    await _alarms();
    unawaited(look());
  }

  // ---- This phone works by itself (safety.md 12zl) ----

  /// How the user set it up, and how it is now. The key is in neither.
  Json workSet = {};
  Map<String, Object?> workNow = const {};
  bool hasKey = false;
  bool get phoneWorks => ((cloud?.now['phones'] as List?) ?? const []).any((one) => (one as Map)['works'] == true);

  Future<void> _openWork() async {
    try {
      workSet = jsonDecode(await phone.secret('work') ?? '{}') as Json;
      hasKey = await phone.secret('work-key') != null;
      workNow = await phone.workState();
      // Android ended it meanwhile: begun anew now that it may be.
      if (workNow['on'] == true && workNow['runs'] != true && linked) {
        await phone.work('again');
        await seeWork();
      }
    } catch (_) {
      // Without it the rest works as ever.
    }
  }

  Future<void> seeWork() async {
    try {
      workNow = await phone.workState();
    } catch (_) {
      return;
    }
    notifyListeners();
  }

  Future<void> setWork(String name, Object? value) async {
    workSet = {...workSet, name: value};
    notifyListeners();
    await _keepWork();
  }

  Future<void> _keepWork() async {
    await phone.keep('work', jsonEncode({...workSet, 'cloud': store.settings['cloud'], 'bangla': banglaOn}));
    await phone.work('look');
  }

  /// Tried with one small question before it is kept.
  Future<bool> workKey(String ai, String key) async {
    final one = brains.where((one) => one.id == ai).firstOrNull;
    if (one == null || !RegExp(r'^[\x21-\x7e]{16,300}$').hasMatch(key)) {
      say(t('That does not look like a key.'));
      return false;
    }
    try {
      await think(one, key, 'Answer only with: OK');
    } on Plain catch (no) {
      say(t(no.why));
      return false;
    } catch (_) {
      say(t('The AI did not answer. Try again.'));
      return false;
    }
    await phone.keep('work-key', key);
    hasKey = true;
    await setWork('ai', ai);
    return true;
  }

  Future<void> workOn(bool on) async {
    if (on) {
      if (!linked) {
        return say(t('Link this phone first.'));
      }
      await _keepWork();
      if (!await phone.work('start')) {
        say(t('Allow notices for Mikuda first. It only works while its notice is shown.'));
      }
    } else {
      await phone.work('stop');
    }
    await seeWork();
    await look();
  }

  // ---- Daily jobs ----

  /// True when it is kept in the cloud.
  Future<bool> keepDaily(Json one) async {
    if (secret(one['what'] as String? ?? '')) {
      say(t('That has a password or a card number in it. I do not keep those.'));
      return false;
    }
    if (!linked) {
      say(t('Link this phone first.'));
      return false;
    }
    var done = false;
    await _try(() async {
      await cloud!.daily({...one, 'offset': clock().timeZoneOffset.inMinutes});
      done = true;
    });
    return done;
  }

  /// The user travelled, or the summer time began: still at the same hour.
  Future<void> _moved() async {
    final offset = clock().timeZoneOffset.inMinutes;
    for (final one in store.all('daily').where((one) => one['from'] == cloud?.now['me'] && one['offset'] != offset)) {
      await cloud?.daily({...one, 'offset': offset});
    }
  }

  /// What the user typed or said.
  Future<void> ask(String said, {String? kind, String helper = '', String ai = '', String to = '', bool aloud = false}) async {
    said = said.trim();
    if (said.isEmpty) {
      return;
    }
    final at = clock();
    void here(String answer) {
      store.here.add({'who': 'you', 'text': said, 'at': at.millisecondsSinceEpoch});
      store.here.add({'who': 'mikuda', 'text': answer, 'at': at.millisecondsSinceEpoch + 1});
      if (aloud) {
        _speak(answer);
      }
    }

    if (secret(said)) {
      // Not even in the chat of this phone.
      return say(t('That has a password or a card number in it. I do not keep those.'));
    }
    final answer = helper.isEmpty ? answerHere(store, said, at) : null;
    if (answer != null) {
      here(answer);
      await _changed();
      if (!rings && store.alarms(at).isNotEmpty) {
        await allowRinging();
      }
      return;
    }
    if (!linked) {
      here(t('Link a cloud first, in Settings. Without it I only do tasks and reminders.'));
      return _changed();
    }
    final does = to.isEmpty ? kind ?? kindOf(said) : 'pc';
    final there = does == 'pc' && to.isEmpty ? computerIn(said, computers) : to;
    final job = store.ask(does, said, helper: helper, ai: ai, to: there, now: at);
    if (aloud) {
      _aloud.add(job['id'] as String);
    }
    if (looking != null && job['kind'] == 'pc') {
      say(t('Sent. It begins there after your click, or by itself if you allowed that on your computer.'));
    }
    await _changed();
    // This phone may be the one that does it: not only at its next round.
    if (workNow['on'] == true) {
      unawaited(cloud?.sync().then((_) => phone.work('look')).catchError((_) => false));
    }
  }

  Future<void> listen(void Function(String words) then) async {
    if (hearing) {
      return phone.stopHearing();
    }
    await phone.quiet();
    hearing = true;
    heard = '';
    notifyListeners();
    final can = await phone.hear(banglaOn, (words, last) {
      if (words.isNotEmpty) {
        heard = words;
      }
      if (last && hearing) {
        hearing = false;
        if (heard.isNotEmpty) {
          then(heard);
        }
      }
      notifyListeners();
    });
    if (!can) {
      hearing = false;
      say(t('I cannot hear here. Allow the microphone for Mikuda.'));
    }
  }

  Future<void> addTask(String text) async {
    if (secret(text)) {
      return say(t('That has a password or a card number in it. I do not keep those.'));
    }
    final wish = understand('add task $text', clock()) ?? Wish(text, null, null);
    store.addTask(wish);
    await _changed();
    if (wish.minute != null && !rings) {
      await allowRinging();
    }
  }

  Future<void> tick(Json task, bool done) {
    store.tick(task, done, clock());
    return _changed();
  }

  Future<void> dropTask(Json task) {
    store.dropTask(task);
    return _changed();
  }

  /// One tap for one thing, on a phone that was unlocked for it.
  Future<void> decide(Json wait, bool yes) async {
    if (yes) {
      final sure = await phone.unlock(t('Say yes to sending this'));
      if (sure == null) {
        return say(t('Set a screen lock on this phone first. A yes needs your face, finger or code.'));
      }
      if (!sure) {
        return;
      }
    }
    await _try(() => cloud!.decide(wait, yes));
    await look();
  }

  /// A look at the computer's screen, after the user's face, finger or code.
  /// Null when it cannot be, and then it is said why.
  Future<Look?> see() async {
    final cloud = this.cloud;
    final key = await phone.secret('screen');
    if (cloud == null) {
      return null;
    }
    if (key == null) {
      say(t('Unlink this phone and link it again, with the newest Mikuda on your computer.'));
      return null;
    }
    // How it is now, not some seconds ago.
    await look();
    if (offline || !pcOn) {
      say(t(offline ? 'No internet' : 'Your computer is off, or Mikuda is closed there.'));
      return null;
    }
    if (cloud.now['screen'] != true) {
      say(t('Switch it on at your computer first: Settings, Phone and cloud, "My phone may see this screen".'));
      return null;
    }
    final sure = await phone.unlock(t('See the screen of your computer'));
    if (sure != true) {
      if (sure == null) {
        say(t('Set a screen lock on this phone first. Seeing your screen needs your face, finger or code.'));
      }
      return null;
    }
    looking?.end('');
    final fresh = looking = Look(cloud.address, cloud.key, key, door: door);
    _unlocked = clock();
    unawaited(fresh.begin());
    return fresh;
  }

  /// The files of this computer, after the user's face, finger or code.
  Future<Files?> filesOf(Json computer) async {
    final cloud = this.cloud;
    final key = await phone.secret('screen');
    if (cloud == null) {
      return null;
    }
    if (key == null) {
      say(t('Unlink this phone and link it again, with the newest Mikuda on your computer.'));
      return null;
    }
    await look();
    final fresh = computers.where((one) => one['id'] == computer['id']).firstOrNull;
    if (offline || fresh == null || fresh['on'] != true) {
      say(t(offline ? 'No internet' : 'Your computer is off, or Mikuda is closed there.'));
      return null;
    }
    if (fresh['files'] != true) {
      say(t('Switch it on at your computer first: Settings, Phone and cloud, "Files for my other devices".'));
      return null;
    }
    final sure = await phone.unlock(t('See the files of your computer'));
    if (sure != true) {
      if (sure == null) {
        say(t('Set a screen lock on this phone first. Your files need your face, finger or code.'));
      }
      return null;
    }
    closeFiles();
    final files = this.files = Files(cloud.address, cloud.key, key, fresh, door: door);
    unawaited(files.start());
    return files;
  }

  Future<void> unlockFiles() async {
    _unlocks = true;
    final sure = await phone.unlock(t('See the files of your computer')).whenComplete(() => _unlocks = false);
    if (sure == true) {
      files?.open();
    }
  }

  void closeFiles() {
    files?.end();
    files = null;
  }

  Future<String?> bringFile(Files files, Json one) async {
    final name = await files.bring(one, await phone.room(), phone.save);
    _passed(files, name, 'It is in Downloads, Mikuda.');
    return name;
  }

  /// A file that came or went stands in the chat of that computer.
  void _passed(Files files, String? name, String said) {
    if (name != null) {
      store.here.add({'who': 'mikuda', 'text': t(said), 'file': name, 'with': files.computer['id'], 'at': clock().millisecondsSinceEpoch});
      unawaited(store.save());
      notifyListeners();
    }
  }

  Future<String?> sendFile(Files files) async {
    _unlocks = true;
    final ({File file, String name})? one;
    try {
      one = await phone.pick();
    } catch (_) {
      say(t('It did not work.'));
      return null;
    } finally {
      _unlocks = false;
    }
    if (one == null) {
      return null;
    }
    try {
      final name = await files.send(one.file, one.name);
      _passed(files, name, 'It is there now, in Downloads, From my devices.');
      return name;
    } finally {
      // The copy that was made for this.
      await one.file.delete().catchError((_) => one!.file);
    }
  }

  DateTime _unlocked = DateTime(2000);

  /// Be the computer's mouse and keyboard, or no longer. It begins with the
  /// user's face, finger or code: the one of a moment ago for the first time,
  /// and a new one each time after.
  Future<void> control() async {
    final look = looking;
    if (look == null || look.over) {
      return;
    }
    if (look.controls) {
      return look.control(false);
    }
    if (!look.may) {
      say(t('Switch it on at your computer first: Settings, Phone and cloud, "My phone may control this computer".'));
      return;
    }
    if (look.had || clock().difference(_unlocked) > const Duration(minutes: 1)) {
      _unlocks = true;
      final sure = await phone.unlock(t('Control your computer')).whenComplete(() => _unlocks = false);
      if (sure != true) {
        return;
      }
    }
    await look.control(true);
  }

  Future<void> stop([String? id]) => _try(() => cloud!.stop(id));

  Future<void> _try(Future<void> Function() what) async {
    try {
      await what();
      notifyListeners();
    } on Refused catch (no) {
      say(no.why);
    } on Unlinked {
      await _gone();
    } catch (_) {
      say(t('Your cloud did not answer. Try again.'));
    }
  }

  Future<bool> link(String text) async {
    final link = readLink(text);
    if (link == null) {
      say(t('That is not a link from Mikuda.'));
      return false;
    }
    var done = false;
    await _try(() async {
      final key = await Cloud.link(link.url, link.code, deviceName(), send: send);
      await phone.keep('key', key);
      await phone.keep('screen', link.screen);
      store.settings['cloud'] = link.url;
      await store.save();
      cloud = Cloud(store, link.url, key, send: send);
      done = true;
    });
    if (done) {
      say(t('This phone is linked.'));
      unawaited(look());
    }
    return done;
  }

  Future<void> unlink() async {
    try {
      await cloud?.unlink();
    } catch (_) {
      // The key goes anyway. The computer can unlink it too.
    }
    await _gone();
  }

  Future<void> _gone() async {
    _timer?.cancel();
    looking?.end('');
    closeFiles();
    // It works for nobody now, and its key goes too.
    await phone.work('stop');
    for (final name in ['work', 'work-key']) {
      await phone.keep(name, null);
    }
    await phone.work('forget');
    workSet = {};
    hasKey = false;
    await seeWork();
    cloud = null;
    _aloud.clear();
    await phone.keep('key', null);
    await phone.keep('screen', null);
    for (final name in ['cloud', 'seen', 'used']) {
      store.settings.remove(name);
    }
    await store.forget();
    await _alarms();
  }

  /// How often each row of the list was opened: the four most used are big.
  void used(String id) {
    final all = (store.settings['used'] as Map?) ?? const {};
    store.settings['used'] = {...all, id: (all[id] as int? ?? 0) + 1};
    unawaited(store.save());
  }

  List<String> most(List<String> ids) {
    final all = (store.settings['used'] as Map?) ?? const {};
    int count(String id) => all[id] as int? ?? 0;
    final order = [...ids.indexed]..sort((a, b) => count(b.$2) != count(a.$2) ? count(b.$2) - count(a.$2) : a.$1 - b.$1);
    return [for (final one in order.take(4)) one.$2];
  }

  Future<void> set(String name, Object value) async {
    store.settings[name] = value;
    if (name == 'bangla') {
      banglaOn = value == true;
      if (workSet.isNotEmpty) {
        await _keepWork();
      }
    }
    notifyListeners();
    await store.save();
  }
}
