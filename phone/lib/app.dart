// The one thing the screens look at: the store, the cloud and the phone.
import 'dart:async';

import 'package:flutter/widgets.dart';

import 'cloud.dart';
import 'mind.dart';
import 'phone.dart';
import 'store.dart';
import 'when.dart';
import 'words.dart';

class App extends ChangeNotifier with WidgetsBindingObserver {
  App(this.phone, {this.send = internet, DateTime Function()? clock}) : clock = clock ?? DateTime.now;
  final Phone phone;
  final Send send;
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

  /// The answers of these jobs are spoken: they were asked by voice.
  final Set<String> _aloud = {};

  bool get linked => cloud != null;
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
  }

  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    _front = state == AppLifecycleState.resumed;
    if (_front) {
      unawaited(look());
    } else {
      _timer?.cancel();
      unawaited(phone.quiet());
    }
  }

  @override
  void dispose() {
    _timer?.cancel();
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

  /// What the user typed or said.
  Future<void> ask(String said, {String? kind, String helper = '', String ai = '', bool aloud = false}) async {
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
    final job = store.ask(kind ?? kindOf(said), said, helper: helper, ai: ai, now: at);
    if (aloud) {
      _aloud.add(job['id'] as String);
    }
    await _changed();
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
    cloud = null;
    _aloud.clear();
    await phone.keep('key', null);
    store.settings.remove('cloud');
    await store.forget();
    await _alarms();
  }

  Future<void> set(String name, Object value) async {
    store.settings[name] = value;
    if (name == 'bangla') {
      banglaOn = value == true;
    }
    notifyListeners();
    await store.save();
  }
}
