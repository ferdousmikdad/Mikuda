// The one list: Mikuda, the helpers, the computers and the day. What is used
// most is big on top.
import 'package:flutter/material.dart';

import 'app.dart';
import 'screens.dart';
import 'store.dart';
import 'tones.dart';
import 'when.dart';
import 'words.dart';
import 'work_page.dart';

class _Row {
  _Row(this.id, this.name, this.sign, this.last, this.open, {this.at, this.fresh = false});
  final String id, name, last;
  final Widget Function(double size) sign;
  final Widget Function() open;
  final int? at;
  final bool fresh;
}

class Home extends StatefulWidget {
  const Home(this.app, {super.key});
  final App app;
  @override
  State<Home> createState() => _HomeState();
}

class _HomeState extends State<Home> {
  final find = TextEditingController();
  App get app => widget.app;

  @override
  void dispose() {
    find.dispose();
    super.dispose();
  }

  List<_Row> rows() {
    final waits = app.store.all('wait').where((one) => one['state'] == 'waits').length;
    final open = app.store.openTasks().length;
    String text(Json? line) => line == null ? '' : (line['who'] == 'you' ? '${t('You')}: ' : '') + (line['file'] as String? ?? lineText(line)).split('\n').first;
    final chat = app.store.chat().lastOrNull;
    final rest = <_Row>[
      for (final one in app.store.all('helper'))
        () {
          final id = one['id'] as String;
          final last = app.store.chatWith(id).lastOrNull;
          return _Row(id, one['name'] as String, (size) => Face(faceOf(one), size: size, works: ['open', 'going'].contains((last?['job'] as Map?)?['state'])), last == null ? one['job'] as String : text(last), () => HelperChat(app, id), at: last?['at'] as int?, fresh: app.store.isNew(id));
        }(),
      for (final one in app.devices)
        () {
          final id = one['id'] as String;
          final last = app.store.chatWith(id).lastOrNull;
          return _Row(id, one['name'] as String, (size) => Sign(signOf(one), on: one['on'] == true, size: size), last == null ? t(one['on'] != true ? 'Off' : one['files'] == true ? 'On, its files can be opened' : 'On') : text(last), () => ComputerPage(app, id), at: last?['at'] as int?, fresh: app.store.isNew(id));
        }(),
    ];
    // What was said last is on top.
    rest.sort((a, b) => (b.at ?? 0).compareTo(a.at ?? 0));
    return [
      _Row('', 'Mikuda', (size) => Face(null, size: size), chat == null ? t('Ask me anything.') : text(chat), () => ChatPage(app), at: chat?['at'] as int?, fresh: app.store.isNew('')),
      _Row('day', t('My day'), (size) => Sign(Icons.today_outlined, size: size), waits > 0 ? '$waits ${t('waiting for you')}' : open > 0 ? '$open ${t('to do')}' : t('Nothing to do. Nice!'), () => DayPage(app), fresh: waits > 0),
      ...rest,
      if (app.store.all('result').isNotEmpty) _Row('results', t('Results'), (size) => Sign(Icons.article_outlined, size: size), app.store.all('result').map((one) => one['name']).join(', '), () => ResultsPage(app)),
    ];
  }

  void open(_Row row) {
    app.used(row.id);
    app.store.seen(row.id);
    push(context, app, row.open).then((_) {
      app.store.seen(row.id);
      if (mounted) {
        setState(() {});
      }
    });
  }

  void add() {
    Widget tile(IconData icon, String title, String? sub, void Function()? then) => ListTile(
          leading: Icon(icon),
          title: Text(t(title)),
          subtitle: sub == null ? null : Text(t(sub)),
          onTap: then == null
              ? null
              : () {
                  Navigator.pop(context);
                  then();
                },
        );
    showModalBottomSheet<void>(
      context: context,
      showDragHandle: true,
      isScrollControlled: true,
      builder: (_) => SafeArea(
        child: SingleChildScrollView(
          child: Column(mainAxisSize: MainAxisSize.min, children: [
            if (!app.linked) tile(Icons.qr_code_scanner, 'Link this phone', null, () => push(context, app, () => SettingsPage(app))),
            tile(Icons.add_task, 'A task or a reminder', null, () => push(context, app, () => DayPage(app))),
            tile(Icons.event_repeat, 'A daily job', null, () => openDaily(context, app)),
            tile(Icons.person_add_alt, 'A helper', 'On your computer, press plus in the list, then "New helper".', null),
            tile(Icons.add_to_queue, 'A computer', 'On your computer: Settings, Phone and cloud, "Add a computer".', null),
          ]),
        ),
      ),
    );
  }

  String _time(int at) {
    final then = DateTime.fromMillisecondsSinceEpoch(at);
    return dayOf(then) == dayOf(app.clock()) ? timeSaid(then.hour * 60 + then.minute) : t(daySaid(dayOf(then), app.clock()));
  }

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final all = rows();
    final words = find.text.trim().toLowerCase();
    final shown = all.where((one) => words.isEmpty || '${one.name} ${one.last}'.toLowerCase().contains(words)).toList();
    final most = app.most(all.map((one) => one.id).toList());
    final top = [for (final id in most) all.firstWhere((one) => one.id == id)];
    final (mark, said) = !app.linked
        ? (Colors.grey, 'Not linked')
        : app.offline
            ? (Colors.orange, 'No internet')
            : app.pcOn
                ? (green, 'Computer on')
                : (blue, app.phoneWorks ? 'Computer off, a phone works' : 'Computer off, the cloud works');
    return Scaffold(
      appBar: AppBar(
        toolbarHeight: 64,
        title: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          const Text('Mikuda', style: TextStyle(fontSize: 24, fontWeight: FontWeight.w700)),
          Row(children: [
            Container(width: 7, height: 7, decoration: BoxDecoration(color: mark, shape: BoxShape.circle)),
            const SizedBox(width: 6),
            Flexible(child: Text(t(said), overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 12, color: tones.quiet))),
          ]),
        ]),
        actions: [
          IconButton.filledTonal(tooltip: t('Settings'), onPressed: () => push(context, app, () => SettingsPage(app)), icon: const Icon(Icons.settings_outlined)),
          const SizedBox(width: 4),
          IconButton.filled(tooltip: t('Add'), style: IconButton.styleFrom(foregroundColor: tones.onInk), onPressed: add, icon: const Icon(Icons.add)),
          const SizedBox(width: 12),
        ],
      ),
      body: SafeArea(
        child: RefreshIndicator(
          onRefresh: app.look,
          child: ListView(padding: const EdgeInsets.only(bottom: 16), children: [
            Padding(
              padding: const EdgeInsets.fromLTRB(14, 4, 14, 10),
              child: TextField(controller: find, onChanged: (_) => setState(() {}), decoration: InputDecoration(hintText: t('Search'), prefixIcon: const Icon(Icons.search, size: 20))),
            ),
            if (words.isEmpty && all.length > 4)
              Padding(
                padding: const EdgeInsets.fromLTRB(8, 2, 8, 10),
                child: Row(crossAxisAlignment: CrossAxisAlignment.start, children: [
                  for (final one in top)
                    Expanded(
                      child: InkWell(
                        key: ValueKey('big ${one.id}'),
                        borderRadius: BorderRadius.circular(16),
                        onTap: () => open(one),
                        child: Column(children: [one.sign(64), const SizedBox(height: 5), Text(one.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 12.5))]),
                      ),
                    ),
                ]),
              ),
            for (final one in shown)
              ListTile(
                key: ValueKey('row ${one.id}'),
                leading: one.sign(46),
                title: Text(one.name, maxLines: 1, overflow: TextOverflow.ellipsis, style: const TextStyle(fontWeight: FontWeight.w600, fontSize: 15.5)),
                subtitle: Text(one.last, maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(color: tones.quiet, fontSize: 13.5)),
                trailing: Column(mainAxisAlignment: MainAxisAlignment.center, crossAxisAlignment: CrossAxisAlignment.end, children: [
                  if (one.at != null) Text(_time(one.at!), style: TextStyle(fontSize: 11.5, color: tones.quiet)),
                  if (one.fresh) Semantics(label: t('New'), child: Container(margin: const EdgeInsets.only(top: 6), width: 9, height: 9, decoration: const BoxDecoration(color: blue, shape: BoxShape.circle))),
                ]),
                onTap: () => open(one),
              ),
          ]),
        ),
      ),
    );
  }
}
