import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:qr_code_dart_scan/qr_code_dart_scan.dart';

import 'app.dart';
import 'mind.dart';
import 'files_page.dart';
import 'list_page.dart';
import 'look_page.dart';
import 'phone.dart';
import 'store.dart';
import 'tones.dart';
import 'when.dart';
import 'words.dart';
import 'work_page.dart';

class Mikuda extends StatelessWidget {
  const Mikuda(this.app, {super.key});
  final App app;

  @override
  Widget build(BuildContext context) => MaterialApp(
        title: 'Mikuda',
        debugShowCheckedModeBanner: false,
        theme: themeOf(Brightness.light),
        darkTheme: themeOf(Brightness.dark),
        home: ListenableBuilder(listenable: app, builder: (_, _) => app.ready ? Noted(app, Home(app)) : const Scaffold(body: Center(child: CircularProgressIndicator()))),
      );
}

/// Says what the app has to say, whichever page is in front.
class Noted extends StatelessWidget {
  const Noted(this.app, this.child, {super.key});
  final App app;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    if (app.note.isNotEmpty) {
      final note = app.note;
      app.note = '';
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (context.mounted) {
          ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(note)));
        }
      });
    }
    return child;
  }
}

/// A page over the list, drawn again when something changes.
Future<void> push(BuildContext context, App app, Widget Function() page) => Navigator.push(context, MaterialPageRoute<void>(builder: (_) => ListenableBuilder(listenable: app, builder: (_, _) => Noted(app, page()))));

/// A page with a name on top.
Widget paged(String title, Widget body) => Scaffold(appBar: AppBar(title: Text(title)), body: SafeArea(child: body));

const kinds = {'ask': 'Ask', 'research': 'Research', 'write': 'Write', 'plan': 'Plan', 'marketing': 'Marketing', 'pc': 'On my computer'};

IconData signOf(Json computer) => computer['kind'] == 'mac' ? Icons.laptop_mac : Icons.desktop_windows_outlined;

/// The line to type or speak in: plus for the kind of work, the microphone to
/// put words in it, and the button to talk, which sends at once.
class AskLine extends StatefulWidget {
  const AskLine(this.app, {this.helper = '', this.first, this.to = '', super.key});
  final App app;
  final String helper;

  /// The kind of job here, until the user chooses another.
  final String? first;

  /// The computer this page is about.
  final String to;
  @override
  State<AskLine> createState() => _AskLineState();
}

class _AskLineState extends State<AskLine> {
  final text = TextEditingController();
  String? chosen;
  bool open = false;

  /// The AI in the cloud for this one. The computer uses its own.
  String ai = '';

  /// The computer this one is for. Empty: any of them.
  late String to = widget.to;

  @override
  void dispose() {
    text.dispose();
    super.dispose();
  }

  void go(String said, {bool aloud = false}) {
    widget.app.ask(said, kind: widget.helper.isEmpty ? chosen ?? widget.first : chosen ?? 'ask', helper: widget.helper, ai: ai, to: to, aloud: aloud);
    text.clear();
    setState(() {
      chosen = null;
      to = widget.to;
      open = false;
    });
  }

  @override
  Widget build(BuildContext context) {
    final app = widget.app;
    final said = app.hearing ? app.heard : text.text;
    final there = to.isEmpty ? computerIn(said, app.computers) : to;
    final kind = to.isNotEmpty ? 'pc' : chosen ?? widget.first ?? (widget.helper.isEmpty ? kindOf(said) : 'ask');
    return Padding(
      padding: const EdgeInsets.fromLTRB(10, 6, 10, 10),
      child: Column(mainAxisSize: MainAxisSize.min, children: [
        if (widget.to.isEmpty && (said.isNotEmpty || open))
          SizedBox(
            height: 44,
            child: ListView(scrollDirection: Axis.horizontal, children: [
              // Which computer, when there are several: first, so it is seen.
              if (kind == 'pc' && app.computers.length > 1)
                for (final one in app.computers)
                  Padding(padding: const EdgeInsets.only(right: 6), child: ChoiceChip(avatar: Icon(signOf(one), size: 16, color: one['on'] == true ? green : Colors.grey), label: Text(one['name'] as String), selected: there == one['id'], onSelected: (_) => setState(() => to = one['id'] as String))),
              for (final one in kinds.entries)
                Padding(padding: const EdgeInsets.only(right: 6), child: ChoiceChip(label: Text(t(one.value)), selected: kind == one.key && (kind != 'pc' || there.isEmpty), onSelected: (_) => setState(() {
                              chosen = one.key;
                              to = '';
                            }))),
              // Which AI, when the cloud has more than one.
              if (kind != 'pc' && !app.pcOn && app.ais.length > 1)
                for (final one in app.ais)
                  Padding(padding: const EdgeInsets.only(right: 6), child: ChoiceChip(avatar: const Icon(Icons.auto_awesome, size: 16), label: Text(one), selected: (ai.isEmpty ? app.ais.first : ai) == one, onSelected: (_) => setState(() => ai = one))),
            ]),
          ),
        Row(crossAxisAlignment: CrossAxisAlignment.end, children: [
          if (widget.to.isEmpty) ...[
            IconButton.filledTonal(tooltip: t('What kind of work'), isSelected: open, onPressed: () => setState(() => open = !open), icon: const Icon(Icons.add)),
            const SizedBox(width: 4),
          ],
          Expanded(
            child: app.hearing
                ? Padding(padding: const EdgeInsets.all(12), child: Text(app.heard.isEmpty ? '…' : app.heard))
                : TextField(controller: text, minLines: 1, maxLines: 5, maxLength: 4000, textCapitalization: TextCapitalization.sentences, onChanged: (_) => setState(() {}), decoration: InputDecoration(hintText: t('Type or speak'), counterText: '')),
          ),
          const SizedBox(width: 4),
          if (!app.hearing && text.text.trim().isEmpty)
            IconButton.filledTonal(
                tooltip: t('Speak, and read it before it goes'),
                onPressed: () => app.listen((words) {
                      if (mounted) {
                        setState(() => text.text = words);
                      }
                    }),
                icon: const Icon(Icons.mic_none)),
          const SizedBox(width: 4),
          if (!app.hearing && text.text.trim().isNotEmpty)
            IconButton.filled(tooltip: t('Ask'), onPressed: () => go(text.text), icon: const Icon(Icons.arrow_upward))
          else
            IconButton.filled(tooltip: t('Talk'), onPressed: () => app.listen((words) => go(words, aloud: true)), icon: Icon(app.hearing ? Icons.stop : Icons.graphic_eq)),
        ]),
      ]),
    );
  }
}

/// A chat: who it is on top, the bubbles, and the line to write in.
class ChatFrame extends StatelessWidget {
  const ChatFrame({required this.sign, required this.name, required this.sub, required this.lines, required this.ask, this.top, this.hello = '', this.actions = const [], super.key});
  final Widget sign;
  final String name, sub, hello;
  final List<Widget> lines;
  final Widget ask;
  final Widget? top;
  final List<Widget> actions;

  @override
  Widget build(BuildContext context) => Scaffold(
        appBar: AppBar(
          titleSpacing: 0,
          shape: Border(bottom: BorderSide(color: Tones.of(context).line)),
          title: Row(children: [
            sign,
            const SizedBox(width: 10),
            Expanded(
              child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
                Text(name, maxLines: 1, overflow: TextOverflow.ellipsis, style: const TextStyle(fontSize: 16, fontWeight: FontWeight.w600)),
                Text(sub, maxLines: 1, overflow: TextOverflow.ellipsis, style: TextStyle(fontSize: 12, color: Tones.of(context).quiet)),
              ]),
            ),
          ]),
          actions: actions,
        ),
        body: SafeArea(
          child: Column(children: [
            ?top,
            Expanded(
              child: lines.isEmpty
                  ? Center(child: SingleChildScrollView(padding: const EdgeInsets.all(32), child: Text(hello, textAlign: TextAlign.center, style: TextStyle(color: Tones.of(context).quiet))))
                  : ListView.builder(reverse: true, padding: const EdgeInsets.all(12), itemCount: lines.length, itemBuilder: (_, at) => lines[lines.length - 1 - at]),
            ),
            ask,
          ]),
        ),
      );
}

/// The bubbles, with the day between them.
List<Widget> bubbles(App app, List<Json> lines, int? face) {
  final all = <Widget>[];
  int? before;
  for (final line in lines) {
    final day = dayOf(DateTime.fromMillisecondsSinceEpoch(line['at'] as int));
    if (day != before) {
      all.add(Small(t(daySaid(day, app.clock()))));
      before = day;
    }
    all.add(Bubble(app, line, face: face));
  }
  return all;
}

/// A small line in the middle of a chat.
class Small extends StatelessWidget {
  const Small(this.text, {super.key});
  final String text;
  @override
  Widget build(BuildContext context) => Padding(padding: const EdgeInsets.symmetric(vertical: 8), child: Text(text, textAlign: TextAlign.center, style: TextStyle(fontSize: 12, color: Tones.of(context).quiet)));
}

class ChatPage extends StatelessWidget {
  const ChatPage(this.app, {super.key});
  final App app;

  @override
  Widget build(BuildContext context) {
    final going = app.store.all('job').any((one) => one['state'] == 'going' && (one['helper'] ?? '') == '');
    return ChatFrame(
      sign: const Face(null, size: 38),
      name: 'Mikuda',
      sub: t(app.offline ? 'No internet' : going ? 'Working on it' : 'Ready'),
      hello: t('Hello! Ask me something, or say "remind me to call Rafi at 5 pm".'),
      lines: [
        ...bubbles(app, app.store.chat(), null),
        for (final one in app.store.all('wait'))
          if (one['state'] == 'waits') WaitBubble(app, one),
      ],
      ask: AskLine(app),
    );
  }
}

/// What is said in a line of a chat.
String lineText(Json line) => line['job'] == null ? line['text'] as String : jobSaid(line['job'] as Json);

String jobSaid(Json job) => switch (job['state']) {
      'done' => job['result'] as String,
      'failed' => job['why'] as String,
      'stopped' => t('Stopped.'),
      'unsent' => t('Waits for the internet'),
      'going' => t('Working on it'),
      _ when job['for_name'] is String && job['for_name'] != '' => '${t('Waits for')} ${job['for_name']}. ${t('It begins there after your click.')}',
      _ => t(job['kind'] == 'pc' ? 'Please open your computer. I do it there after your click.' : 'Waits'),
    };

/// The shape of a bubble: mine on the right, theirs in their colour on the left.
class Round extends StatelessWidget {
  const Round(this.child, {this.mine = false, this.face, super.key});
  final Widget child;
  final bool mine;
  final int? face;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    const round = Radius.circular(18), small = Radius.circular(5);
    return Align(
      alignment: mine ? Alignment.centerRight : Alignment.centerLeft,
      child: Container(
        margin: const EdgeInsets.symmetric(vertical: 4),
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 9),
        constraints: BoxConstraints(maxWidth: MediaQuery.sizeOf(context).width * .82),
        decoration: BoxDecoration(color: mine ? tones.mine : tones.tint(face), borderRadius: BorderRadius.only(topLeft: round, topRight: round, bottomLeft: mine ? round : small, bottomRight: mine ? small : round)),
        child: DefaultTextStyle.merge(style: TextStyle(color: mine ? tones.onMine : tones.words, fontSize: 15), child: child),
      ),
    );
  }
}

/// A button in a bubble.
ButtonStyle inBubble(BuildContext context) => TextButton.styleFrom(backgroundColor: Tones.of(context).back, foregroundColor: Tones.of(context).words, visualDensity: VisualDensity.compact);

class Bubble extends StatelessWidget {
  const Bubble(this.app, this.line, {this.face, super.key});
  final App app;
  final Json line;
  final int? face;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context);
    final job = line['job'] as Json?;
    final text = lineText(line);
    final small = TextStyle(fontSize: 12, color: tones.quiet);
    final sources = (job?['sources'] as List?)?.cast<Json>() ?? const [];
    final by = line['by'] is String ? app.store.all('helper').where((one) => one['name'] == line['by']).firstOrNull : null;
    final from = [if (line['by'] is String) line['by'] as String, if (line['pc'] == true) t('On my computer')].join(' · ');
    return Round(
      mine: line['who'] == 'you',
      face: by == null ? face : faceOf(by),
      Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        if (from.isNotEmpty && line['who'] != 'you') Text(from, style: small),
        SelectableText(text),
        if (line['file'] is String)
          Container(
            margin: const EdgeInsets.only(top: 8),
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 9),
            decoration: BoxDecoration(color: tones.back, borderRadius: BorderRadius.circular(12)),
            child: Row(mainAxisSize: MainAxisSize.min, children: [
              const Icon(Icons.insert_drive_file_outlined, size: 20),
              const SizedBox(width: 10),
              Flexible(child: Text(line['file'] as String, style: TextStyle(fontWeight: FontWeight.w600, color: tones.words))),
            ]),
          ),
        for (final (at, one) in sources.indexed) Padding(padding: const EdgeInsets.only(top: 4), child: SelectableText('[${at + 1}] ${one['title']}\n${one['url']}', style: small)),
        if (job?['state'] == 'done')
          Padding(
            padding: const EdgeInsets.only(top: 6),
            child: TextButton.icon(
              style: inBubble(context),
              onPressed: () {
                Clipboard.setData(ClipboardData(text: text));
                app.say(t('Copied'));
              },
              icon: const Icon(Icons.copy, size: 15),
              label: Text(t('Copy')),
            ),
          ),
        if (job != null && ['open', 'going'].contains(job['state'])) Padding(padding: const EdgeInsets.only(top: 6), child: TextButton.icon(style: inBubble(context), onPressed: () => app.stop(job['id'] as String), icon: const Icon(Icons.stop, size: 16), label: Text(t('Stop')))),
      ]),
    );
  }
}

/// One that waits for a yes, in the chat.
class WaitBubble extends StatelessWidget {
  const WaitBubble(this.app, this.wait, {super.key});
  final App app;
  final Json wait;

  @override
  Widget build(BuildContext context) => Round(Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text(t('Shall I send this?'), style: const TextStyle(fontWeight: FontWeight.w600)),
        const SizedBox(height: 6),
        WaitWords(app, wait),
      ]));
}

class DayPage extends StatefulWidget {
  const DayPage(this.app, {super.key});
  final App app;
  @override
  State<DayPage> createState() => _DayPageState();
}

class _DayPageState extends State<DayPage> {
  final text = TextEditingController();

  @override
  void dispose() {
    text.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final app = widget.app;
    final now = app.clock();
    final waits = app.store.all('wait').where((one) => ['waits', 'yes', 'failed'].contains(one['state'])).toList();
    final open = app.store.openTasks();
    final bells = app.store.all('note').where((one) => one['due'] is int && (one['due'] as int) * 1000 > now.millisecondsSinceEpoch).toList();
    void add(String what) {
      if (what.trim().isNotEmpty) {
        app.addTask(what.trim());
        text.clear();
      }
    }

    return paged(t('My day'), RefreshIndicator(
      onRefresh: app.look,
      child: ListView(padding: const EdgeInsets.only(bottom: 24), children: [
        if (waits.isNotEmpty) _head(context, 'Waiting for you'),
        for (final one in waits) WaitCard(app, one),
        _head(context, 'Tasks'),
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 4),
          child: TextField(controller: text, maxLength: 200, onSubmitted: add, textInputAction: TextInputAction.done, decoration: InputDecoration(hintText: t('Add a task, like: feed the goats at 9 am'), counterText: '', suffixIcon: IconButton(tooltip: t('Tasks'), onPressed: () => add(text.text), icon: const Icon(Icons.add)))),
        ),
        if (open.isEmpty) Padding(padding: const EdgeInsets.all(16), child: Text(t('Nothing to do. Nice!'))),
        for (final one in open)
          ListTile(
            leading: Checkbox(value: false, onChanged: (_) => app.tick(one, true)),
            title: Text(one['what'] as String),
            subtitle: one['day'] == null ? null : Text([t(daySaid(one['day'] as int, now)), if (one['at'] != null) timeSaid(one['at'] as int)].join(', '), style: (one['day'] as int) < dayOf(now) ? TextStyle(color: Theme.of(context).colorScheme.error) : null),
            trailing: IconButton(tooltip: t('Delete'), onPressed: () => app.dropTask(one), icon: const Icon(Icons.close)),
          ),
        if (bells.isNotEmpty) _head(context, 'Reminders on your computer'),
        for (final one in bells)
          ListTile(leading: const Icon(Icons.alarm), title: Text(one['what'] as String), subtitle: Text(_when(DateTime.fromMillisecondsSinceEpoch((one['due'] as int) * 1000), now))),
      ]),
    ));
  }

  String _when(DateTime at, DateTime now) => '${t(daySaid(dayOf(at), now))}, ${timeSaid(at.hour * 60 + at.minute)}';
}

Widget _head(BuildContext context, String text) => Padding(padding: const EdgeInsets.fromLTRB(16, 18, 16, 6), child: Text(t(text), style: Theme.of(context).textTheme.titleMedium));

/// One that waits, whole: every word, before the buttons.
class WaitCard extends StatelessWidget {
  const WaitCard(this.app, this.wait, {super.key});
  final App app;
  final Json wait;
  @override
  Widget build(BuildContext context) => Card(child: Padding(padding: const EdgeInsets.all(16), child: WaitWords(app, wait)));
}

class WaitWords extends StatelessWidget {
  const WaitWords(this.app, this.wait, {super.key});
  final App app;
  final Json wait;

  @override
  Widget build(BuildContext context) {
    final state = wait['state'];
    String text(String name) => wait[name] as String? ?? '';
    return Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
      Text('${t('To')}: ${text('to')}', style: const TextStyle(fontWeight: FontWeight.w600)),
      if (text('subject').isNotEmpty) Text(text('subject'), style: const TextStyle(fontWeight: FontWeight.w600)),
      if (text('file').isNotEmpty) Text('📎 ${text('file')}'),
      const SizedBox(height: 8),
      SelectableText(text('words')),
      const SizedBox(height: 8),
      if (state == 'failed') Text('${t('Not sent')}: ${text('why')}', style: TextStyle(color: Theme.of(context).colorScheme.error)),
      if (state == 'yes') Text(t('Yes. It goes out when your computer is on.')),
      if (state == 'waits' && wait['here'] == true) Text(t('This one needs your computer.'), style: Theme.of(context).textTheme.bodySmall),
      if (state == 'waits')
        Wrap(spacing: 8, children: [
          if (wait['here'] != true) FilledButton(onPressed: () => app.decide(wait, true), child: Text(t('Yes, send it'))),
          TextButton(style: inBubble(context), onPressed: () => app.decide(wait, false), child: Text(t('No'))),
        ]),
    ]);
  }
}

class ResultsPage extends StatelessWidget {
  const ResultsPage(this.app, {super.key});
  final App app;

  @override
  Widget build(BuildContext context) => paged(
      t('Results'),
      ListView(children: [
        for (final one in app.store.all('result'))
          ListTile(leading: const Icon(Icons.article_outlined), title: Text(one['name'] as String), onTap: () => push(context, app, () => paged(one['name'] as String, SingleChildScrollView(padding: const EdgeInsets.all(16), child: SelectableText(one['text'] as String))))),
      ]));
}

class HelperChat extends StatelessWidget {
  const HelperChat(this.app, this.id, {super.key});
  final App app;
  final String id;

  @override
  Widget build(BuildContext context) {
    final one = app.store.items['helper $id'];
    // Gone on the computer meanwhile, or this phone was unlinked.
    if (one == null) {
      return paged('', Center(child: Text(t('This helper is no longer there.'))));
    }
    final face = faceOf(one);
    return ChatFrame(
      sign: Face(face, size: 38),
      name: one['name'] as String,
      sub: one['job'] as String,
      hello: one['job'] as String,
      lines: bubbles(app, app.store.chatWith(id), face),
      ask: AskLine(app, helper: id),
    );
  }
}

/// One of the user's computers: its files, its screen, and work for it.
class ComputerPage extends StatelessWidget {
  const ComputerPage(this.app, this.id, {super.key});
  final App app;
  final String id;

  @override
  Widget build(BuildContext context) {
    final one = app.devices.where((one) => one['id'] == id).firstOrNull;
    if (one == null) {
      return paged('', Center(child: Text(t('This computer is no longer there.'))));
    }
    final on = one['on'] == true;
    // The live screen is that of the computer that works for the phone.
    final shows = on && app.devices.where((one) => one['on'] == true).first['id'] == id;
    return ChatFrame(
      sign: Sign(signOf(one), on: on, size: 38),
      name: one['name'] as String,
      sub: t(on ? 'On' : 'Off'),
      hello: t(on ? 'Write what it shall do. It begins there after your click.' : 'It is off. What you write here waits for it.'),
      top: Padding(
        padding: const EdgeInsets.fromLTRB(12, 10, 12, 2),
        child: Row(children: [
          Expanded(child: FilledButton.icon(onPressed: on && one['files'] == true ? () => openFiles(context, app, one) : null, icon: const Icon(Icons.folder_open, size: 18), label: Text(t('Files')))),
          if (shows) ...[
            const SizedBox(width: 8),
            Expanded(child: FilledButton.tonalIcon(onPressed: () => openLook(context, app), icon: const Icon(Icons.desktop_windows_outlined, size: 18), label: Text(t('See it')))),
          ],
        ]),
      ),
      lines: bubbles(app, app.store.chatWith(id), null),
      // A cloud with an older program does not know which computer.
      ask: app.computers.isEmpty ? AskLine(app, first: 'pc') : AskLine(app, to: id),
    );
  }
}

class SettingsPage extends StatelessWidget {
  const SettingsPage(this.app, {super.key});
  final App app;

  @override
  Widget build(BuildContext context) {
    final now = app.cloud?.now ?? const {};
    return paged(t('Settings'), ListView(children: [
      if (!app.linked)
        Card(
          child: Padding(
            padding: const EdgeInsets.all(16),
            child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
              Text(t('Link this phone'), style: Theme.of(context).textTheme.titleMedium),
              const SizedBox(height: 8),
              Text(t('On your computer open Settings, Phone and cloud, and click "Link a phone".')),
              Text(t('Works without it too: tasks and reminders.'), style: Theme.of(context).textTheme.bodySmall),
              const SizedBox(height: 12),
              Wrap(spacing: 8, children: [
                FilledButton.icon(onPressed: () => Navigator.push(context, MaterialPageRoute<void>(builder: (_) => ScanPage(app))), icon: const Icon(Icons.qr_code_scanner), label: Text(t('Link this phone'))),
                OutlinedButton(onPressed: () async => app.link(await pasted() ?? ''), child: Text(t('Paste the link'))),
              ]),
            ]),
          ),
        ),
      SwitchListTile(title: const Text('বাংলা'), value: banglaOn, onChanged: (on) => app.set('bangla', on)),
      SwitchListTile(title: Text(t('Speak the answers')), subtitle: Text(t('Only answers to what you said by voice.')), value: app.speaks, onChanged: (on) => app.set('speak', on)),
      ListTile(title: Text(t('Reminders may ring')), subtitle: Text(t('Allow it, so a reminder rings also when the app is closed.')), trailing: app.rings ? Text(t('On')) : FilledButton.tonal(onPressed: app.allowRinging, child: Text(t('Allow')))),
      Padding(padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8), child: Text(t("Your voice is turned into words by this phone's own service. That may use the internet."), style: Theme.of(context).textTheme.bodySmall)),
      ListTile(leading: const Icon(Icons.nights_stay_outlined), title: Text(t('This phone works when my computers are off')), subtitle: app.workNow['on'] == true ? Text(t('On')) : null, trailing: const Icon(Icons.chevron_right), onTap: () => openWork(context, app)),
      ListTile(leading: const Icon(Icons.event_repeat), title: Text(t('Daily jobs')), trailing: const Icon(Icons.chevron_right), onTap: () => openDaily(context, app)),
      if (app.linked) ...[
        if (app.computers.isNotEmpty) ListTile(title: Text(t('My computers'), style: Theme.of(context).textTheme.titleMedium)),
        for (final one in app.computers) ListTile(leading: Icon(signOf(one)), title: Text(one['name'] as String), trailing: one['on'] == true && one['files'] == true ? TextButton.icon(icon: const Icon(Icons.folder_open), label: Text(t('Files')), onPressed: () => openFiles(context, app, one)) : Text(t(one['on'] == true ? 'On' : 'Off'))),
        if (now['limit'] != null) ListTile(title: Text(t('AI answers today')), trailing: Text('${now['asks']} / ${now['limit']}')),
        ListTile(leading: const Icon(Icons.stop_circle_outlined), title: Text(t('Stop all work')), onTap: app.stop),
        ListTile(leading: const Icon(Icons.link_off), title: Text(t('Unlink this phone')), onTap: () => _unlink(context)),
      ],
      ListTile(leading: const Icon(Icons.info_outline), title: Text(t('Libraries and their licences')), onTap: () => showLicensePage(context: context, applicationName: 'Mikuda')),
    ]));
  }

  Future<void> _unlink(BuildContext context) async {
    final sure = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(t('Unlink this phone')),
        content: Text(t('All of it is deleted from this phone. Your computer and cloud keep theirs.')),
        actions: [TextButton(onPressed: () => Navigator.pop(context, false), child: Text(t('Cancel'))), FilledButton(onPressed: () => Navigator.pop(context, true), child: Text(t('Unlink this phone')))],
      ),
    );
    if (sure == true) {
      await app.unlink();
    }
  }
}

class ScanPage extends StatefulWidget {
  const ScanPage(this.app, {super.key});
  final App app;
  @override
  State<ScanPage> createState() => _ScanPageState();
}

class _ScanPageState extends State<ScanPage> {
  bool busy = false;

  @override
  Widget build(BuildContext context) => Scaffold(
        appBar: AppBar(title: Text(t('Point the camera at the code'))),
        body: QRCodeDartScanView(
          formats: const [BarcodeFormat.qrCode],
          onCameraError: (_) {
            if (mounted && !busy) {
              busy = true;
              widget.app.say(t('I cannot use the camera here. Allow it for Mikuda, or paste the link.'));
              Navigator.pop(context);
            }
          },
          onCapture: (got) async {
            // Other codes are left alone, and one code is used once.
            if (busy || !got.text.startsWith('mikuda://')) {
              return;
            }
            busy = true;
            final to = Navigator.of(context);
            await widget.app.link(got.text);
            to.pop();
          },
        ),
      );
}
