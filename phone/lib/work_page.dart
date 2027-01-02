// "This phone works when my computers are off", and the daily jobs.
import 'dart:async';

import 'package:flutter/material.dart';

import 'app.dart';
import 'brain.dart';
import 'mind.dart';
import 'screens.dart';
import 'store.dart';
import 'tones.dart';
import 'when.dart';
import 'words.dart';
import 'worker.dart' show usualLimit;

void openWork(BuildContext context, App app) {
  unawaited(app.seeWork());
  push(context, app, () => paged(t('When my computers are off'), WorkPage(app))).then((_) => app.seeWork());
}

/// Where the makers of phones hide their own switch for it.
String? guideOf(String maker) => switch (maker) {
      'xiaomi' || 'redmi' || 'poco' => 'On this phone also: Settings, Apps, Mikuda: switch "Autostart" on, and set "Battery saver" to "No restrictions".',
      'oppo' || 'realme' || 'oneplus' => 'On this phone also: Settings, Apps, Mikuda, Battery usage: allow background activity and auto launch.',
      'vivo' => 'On this phone also: Settings, Battery: allow high background power use for Mikuda, and allow Autostart.',
      'huawei' || 'honor' => 'On this phone also: Settings, Battery, App launch: set Mikuda to "Manage manually", and switch all three on.',
      'samsung' => 'On this phone also: Settings, Battery, Background usage limits: put Mikuda under "Never sleeping apps".',
      _ => null,
    };

class WorkPage extends StatefulWidget {
  const WorkPage(this.app, {super.key});
  final App app;
  @override
  State<WorkPage> createState() => _WorkPageState();
}

class _WorkPageState extends State<WorkPage> with WidgetsBindingObserver {
  final key = TextEditingController();
  String? chosen;
  bool busy = false;
  Timer? _timer;
  App get app => widget.app;

  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    _timer = Timer.periodic(const Duration(seconds: 5), (_) => app.seeWork());
  }

  // Back from Android's page for the battery.
  @override
  void didChangeAppLifecycleState(AppLifecycleState state) {
    if (state == AppLifecycleState.resumed) {
      unawaited(app.seeWork());
    }
  }

  @override
  void dispose() {
    _timer?.cancel();
    WidgetsBinding.instance.removeObserver(this);
    key.dispose();
    super.dispose();
  }

  Future<void> wait(Future<void> Function() what) async {
    setState(() => busy = true);
    await what();
    if (mounted) {
      setState(() => busy = false);
    }
  }

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context), set = app.workSet, now = app.workNow;
    final on = now['on'] == true;
    final ai = chosen ?? set['ai'] as String? ?? brains.first.id;
    final limit = set['limit'] as int? ?? usualLimit;
    final guide = guideOf(now['maker'] as String? ?? '');
    final status = now['status'] as String? ?? '';
    Widget small(String text) => Padding(padding: const EdgeInsets.fromLTRB(16, 2, 16, 10), child: Text(t(text), style: TextStyle(color: tones.quiet, fontSize: 13)));
    Widget head(String text) => Padding(padding: const EdgeInsets.fromLTRB(16, 18, 16, 6), child: Text(t(text), style: Theme.of(context).textTheme.titleMedium));
    return ListView(padding: const EdgeInsets.only(bottom: 24), children: [
      if (now['can'] != true)
        small('This phone is too old for it. It needs Android 8 or newer.')
      else ...[
        SwitchListTile(
          title: Text(t('This phone works when my computers are off')),
          subtitle: Text(on ? t(status.isEmpty ? 'Starting…' : status) : t('Off')),
          value: on,
          onChanged: busy || (!on && !app.hasKey) ? null : (to) => wait(() => app.workOn(to)),
        ),
        small('Research, texts, plans and questions. It cannot send, pay or delete, and opens no other app. Your computer goes first, then this phone, then the cloud. A notice is shown all the time it is on.'),
        head('Its AI'),
        if (app.hasKey && chosen == null)
          ListTile(
            leading: const Icon(Icons.auto_awesome),
            title: Text(brains.where((one) => one.id == ai).firstOrNull?.title ?? ''),
            subtitle: Text(t('The key is in the safe store of this phone.')),
            trailing: TextButton(onPressed: () => setState(() => chosen = ai), child: Text(t('Change'))),
          )
        else
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 16),
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Wrap(spacing: 6, children: [for (final one in brains) ChoiceChip(label: Text(one.title), selected: ai == one.id, onSelected: (_) => setState(() => chosen = one.id))]),
              const SizedBox(height: 8),
              TextField(controller: key, obscureText: true, autocorrect: false, enableSuggestions: false, onChanged: (_) => setState(() {}), decoration: InputDecoration(hintText: t('Your key for this AI'))),
              const SizedBox(height: 8),
              FilledButton(
                onPressed: busy || key.text.trim().isEmpty
                    ? null
                    : () => wait(() async {
                          if (await app.workKey(ai, key.text.trim())) {
                            key.clear();
                            chosen = null;
                          }
                        }),
                child: Text(t(busy ? 'One moment…' : 'Try it and keep it')),
              ),
            ]),
          ),
        const SizedBox(height: 6),
        small('The key stays on this phone and goes only to that AI. One small question tries it.'),
        ListTile(
          title: Text(t('AI answers a day, at most')),
          subtitle: Text('${t('Today')}: ${now['asks'] ?? 0} / $limit'),
          trailing: DropdownButton<int>(value: limit, underline: const SizedBox(), items: [for (final one in {10, 25, usualLimit, 100, 200, limit}.toList()..sort()) DropdownMenuItem(value: one, child: Text('$one'))], onChanged: (to) => app.setWork('limit', to)),
        ),
        head('Battery'),
        SwitchListTile(title: Text(t('Only while it charges')), subtitle: Text(t('Best for an old phone that stays on its charger.')), value: set['charging'] == true, onChanged: (to) => app.setWork('charging', to)),
        small('Under 20 % it pauses by itself, until it charges or is over 25 % again.'),
        if (now['free'] == true)
          ListTile(leading: const Icon(Icons.check_circle_outline, color: green), title: Text(t('Android lets it work also when the screen is off.')))
        else
          ListTile(
            leading: const Icon(Icons.battery_alert_outlined),
            title: Text(t('Android may put it to sleep')),
            subtitle: Text(t('Open the list, choose "All apps", find Mikuda, and choose "Do not optimise".')),
            trailing: FilledButton.tonal(onPressed: () => app.phone.work('battery'), child: Text(t('Open'))),
          ),
        if (guide != null) small(guide),
      ],
      ListTile(leading: const Icon(Icons.event_repeat), title: Text(t('Daily jobs')), onTap: () => openDaily(context, app)),
    ]);
  }
}

void openDaily(BuildContext context, App app) => push(context, app, () => DailyPage(app));

class DailyPage extends StatelessWidget {
  const DailyPage(this.app, {super.key});
  final App app;

  @override
  Widget build(BuildContext context) {
    final all = app.store.all('daily')..sort((a, b) => (a['minute'] as int).compareTo(b['minute'] as int));
    return Scaffold(
      appBar: AppBar(title: Text(t('Daily jobs'))),
      floatingActionButton: app.linked && all.length < 10 ? FloatingActionButton(tooltip: t('Add'), onPressed: () => change(context, null), child: const Icon(Icons.add)) : null,
      body: SafeArea(
        child: ListView(padding: const EdgeInsets.only(bottom: 90), children: [
          Padding(padding: const EdgeInsets.all(16), child: Text(t(app.linked ? 'Each begins at its time, every day. Your computer does it if it is on, else this phone or the cloud. The answer comes in the chat with Mikuda.' : 'Link this phone first.'))),
          for (final one in all)
            ListTile(
              key: ValueKey('daily ${one['id']}'),
              title: Text(one['what'] as String, maxLines: 2, overflow: TextOverflow.ellipsis),
              subtitle: Text('${timeSaid(one['minute'] as int)}, ${t(kinds[one['kind']] ?? '')}'),
              trailing: Switch(value: one['on'] == true, onChanged: (on) => app.keepDaily({...one, 'on': on})),
              onTap: () => change(context, one),
            ),
        ]),
      ),
    );
  }

  void change(BuildContext context, Json? old) => showModalBottomSheet<void>(context: context, showDragHandle: true, isScrollControlled: true, builder: (_) => _DailySheet(app, old));
}

class _DailySheet extends StatefulWidget {
  const _DailySheet(this.app, this.old);
  final App app;
  final Json? old;
  @override
  State<_DailySheet> createState() => _DailySheetState();
}

class _DailySheetState extends State<_DailySheet> {
  late final text = TextEditingController(text: widget.old?['what'] as String?);
  late int minute = widget.old?['minute'] as int? ?? 7 * 60;
  late String? chosen = widget.old?['kind'] as String?;

  /// What needs the computer is not done daily from here.
  String get kind => chosen ?? (kindOf(text.text) == 'pc' ? 'ask' : kindOf(text.text));

  @override
  void dispose() {
    text.dispose();
    super.dispose();
  }

  Future<void> close(Future<bool> Function() what) async {
    final there = Navigator.of(context);
    if (await what() && mounted) {
      there.pop();
    }
  }

  @override
  Widget build(BuildContext context) => SafeArea(
        child: SingleChildScrollView(
          padding: EdgeInsets.fromLTRB(16, 0, 16, 16 + MediaQuery.viewInsetsOf(context).bottom),
          child: Column(crossAxisAlignment: CrossAxisAlignment.start, mainAxisSize: MainAxisSize.min, children: [
            TextField(controller: text, maxLength: 1000, minLines: 1, maxLines: 4, onChanged: (_) => setState(() {}), decoration: InputDecoration(hintText: t('What shall be done each day?'), counterText: '')),
            const SizedBox(height: 10),
            Wrap(spacing: 6, children: [
              for (final one in kinds.entries)
                if (one.key != 'pc') ChoiceChip(label: Text(t(one.value)), selected: kind == one.key, onSelected: (_) => setState(() => chosen = one.key)),
            ]),
            ListTile(
              contentPadding: EdgeInsets.zero,
              leading: const Icon(Icons.schedule),
              title: Text(timeSaid(minute)),
              onTap: () async {
                final at = await showTimePicker(context: context, initialTime: TimeOfDay(hour: minute ~/ 60, minute: minute % 60));
                if (at != null && mounted) {
                  setState(() => minute = at.hour * 60 + at.minute);
                }
              },
            ),
            Row(children: [
              FilledButton(onPressed: text.text.trim().isEmpty ? null : () => close(() => widget.app.keepDaily({...?widget.old, 'id': widget.old?['id'] ?? newId(), 'what': text.text.trim(), 'kind': kind, 'minute': minute, 'on': widget.old?['on'] ?? true})), child: Text(t('Save'))),
              const SizedBox(width: 8),
              if (widget.old != null) TextButton(onPressed: () => close(() => widget.app.keepDaily({'id': widget.old!['id'], 'gone': true})), child: Text(t('Delete'))),
            ]),
          ]),
        ),
      );
}
