import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:qr_code_dart_scan/qr_code_dart_scan.dart';

import 'app.dart';
import 'mind.dart';
import 'files_page.dart';
import 'look_page.dart';
import 'phone.dart';
import 'store.dart';
import 'when.dart';
import 'words.dart';

const _blue = Color(0xff0a7aff);

class Mikuda extends StatelessWidget {
  const Mikuda(this.app, {super.key});
  final App app;

  ThemeData _look(Brightness light) => ThemeData(
        colorScheme: ColorScheme.fromSeed(seedColor: _blue, brightness: light),
        cardTheme: const CardThemeData(margin: EdgeInsets.symmetric(horizontal: 12, vertical: 6)),
        inputDecorationTheme: const InputDecorationTheme(border: OutlineInputBorder(borderRadius: BorderRadius.all(Radius.circular(24))), contentPadding: EdgeInsets.symmetric(horizontal: 18, vertical: 12)),
      );

  @override
  Widget build(BuildContext context) => MaterialApp(
        title: 'Mikuda',
        debugShowCheckedModeBanner: false,
        theme: _look(Brightness.light),
        darkTheme: _look(Brightness.dark),
        home: ListenableBuilder(listenable: app, builder: (_, _) => app.ready ? Home(app) : const Scaffold(body: Center(child: CircularProgressIndicator()))),
      );
}

class Home extends StatefulWidget {
  const Home(this.app, {super.key});
  final App app;
  @override
  State<Home> createState() => _HomeState();
}

class _HomeState extends State<Home> {
  int at = 0;

  @override
  Widget build(BuildContext context) {
    final app = widget.app;
    if (app.note.isNotEmpty) {
      final note = app.note;
      app.note = '';
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) {
          ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(note)));
        }
      });
    }
    final waits = app.store.all('wait').where((one) => one['state'] == 'waits').length;
    final (mark, said) = !app.linked
        ? (Colors.grey, 'Not linked')
        : app.offline
            ? (Colors.orange, 'No internet')
            : app.pcOn
                ? (Colors.green, 'Computer on')
                : (_blue, 'Computer off, the cloud works');
    return Scaffold(
      appBar: AppBar(
        title: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text(t(['Chat', 'My day', 'Helpers', 'Settings'][at])),
          Row(children: [
            Container(width: 8, height: 8, decoration: BoxDecoration(color: mark, shape: BoxShape.circle)),
            const SizedBox(width: 6),
            Flexible(child: Text(t(said), overflow: TextOverflow.ellipsis, style: Theme.of(context).textTheme.bodySmall)),
          ]),
        ]),
        actions: [
          if (app.linked) IconButton(tooltip: t('See my computer'), icon: const Icon(Icons.desktop_windows_outlined), onPressed: () => openLook(context, app)),
        ],
      ),
      body: SafeArea(child: [ChatPage(app), DayPage(app), HelpersPage(app), SettingsPage(app)][at]),
      bottomNavigationBar: NavigationBar(
        selectedIndex: at,
        onDestinationSelected: (to) => setState(() => at = to),
        destinations: [
          NavigationDestination(icon: const Icon(Icons.chat_bubble_outline), label: t('Chat')),
          NavigationDestination(icon: Badge(isLabelVisible: waits > 0, label: Text('$waits'), child: const Icon(Icons.today_outlined)), label: t('My day')),
          NavigationDestination(icon: const Icon(Icons.groups_outlined), label: t('Helpers')),
          NavigationDestination(icon: const Icon(Icons.settings_outlined), label: t('Settings')),
        ],
      ),
    );
  }
}

const kinds = {'ask': 'Ask', 'research': 'Research', 'write': 'Write', 'plan': 'Plan', 'marketing': 'Marketing', 'pc': 'On my computer'};

IconData _sign(Json computer) => computer['kind'] == 'mac' ? Icons.laptop_mac : Icons.desktop_windows_outlined;

/// The line to type or speak in, with the kind of job under it.
class AskLine extends StatefulWidget {
  const AskLine(this.app, {this.helper = '', this.first, super.key});
  final App app;
  final String helper;

  /// The kind of job here, until the user chooses another.
  final String? first;
  @override
  State<AskLine> createState() => _AskLineState();
}

class _AskLineState extends State<AskLine> {
  final text = TextEditingController();
  String? chosen;

  /// The AI in the cloud for this one. The computer uses its own.
  String ai = '';

  /// The computer this one is for. Empty: any of them.
  String to = '';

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
      to = '';
    });
  }

  @override
  Widget build(BuildContext context) {
    final app = widget.app;
    final said = app.hearing ? app.heard : text.text;
    final there = to.isEmpty ? computerIn(said, app.computers) : to;
    final kind = to.isNotEmpty ? 'pc' : chosen ?? widget.first ?? (widget.helper.isEmpty ? kindOf(said) : 'ask');
    return Material(
      elevation: 3,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(12, 8, 12, 8),
        child: Column(mainAxisSize: MainAxisSize.min, children: [
          if (said.isNotEmpty)
            SizedBox(
              height: 44,
              child: ListView(scrollDirection: Axis.horizontal, children: [
                // Which computer, when there are several: first, so it is seen.
                if (kind == 'pc' && app.computers.length > 1)
                  for (final one in app.computers)
                    Padding(padding: const EdgeInsets.only(right: 6), child: ChoiceChip(avatar: Icon(_sign(one), size: 16, color: one['on'] == true ? Colors.green : Colors.grey), label: Text(one['name'] as String), selected: there == one['id'], onSelected: (_) => setState(() => to = one['id'] as String))),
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
          Row(children: [
            Expanded(
              child: app.hearing
                  ? Padding(padding: const EdgeInsets.all(12), child: Text(app.heard.isEmpty ? '…' : app.heard))
                  : TextField(controller: text, minLines: 1, maxLines: 5, maxLength: 4000, textCapitalization: TextCapitalization.sentences, onChanged: (_) => setState(() {}), decoration: InputDecoration(hintText: t('Type or speak'), counterText: '')),
            ),
            const SizedBox(width: 6),
            if (!app.hearing && text.text.trim().isNotEmpty)
              IconButton.filled(tooltip: t('Ask'), onPressed: () => go(text.text), icon: const Icon(Icons.arrow_upward))
            else
              IconButton.filledTonal(tooltip: t('Type or speak'), onPressed: () => app.listen((words) => go(words, aloud: true)), icon: Icon(app.hearing ? Icons.stop : Icons.mic_none)),
          ]),
        ]),
      ),
    );
  }
}

class ChatPage extends StatelessWidget {
  const ChatPage(this.app, {super.key});
  final App app;

  @override
  Widget build(BuildContext context) {
    final lines = app.store.chat().reversed.toList();
    return Column(children: [
      Expanded(
        child: lines.isEmpty
            ? Center(child: Padding(padding: const EdgeInsets.all(32), child: Text(t('Hello! Ask me something, or say "remind me to call Rafi at 5 pm".'), textAlign: TextAlign.center)))
            : ListView.builder(reverse: true, padding: const EdgeInsets.all(12), itemCount: lines.length, itemBuilder: (_, at) => Bubble(app, lines[at])),
      ),
      AskLine(app),
    ]);
  }
}

class Bubble extends StatelessWidget {
  const Bubble(this.app, this.line, {super.key});
  final App app;
  final Json line;

  @override
  Widget build(BuildContext context) {
    final colors = Theme.of(context).colorScheme;
    final mine = line['who'] == 'you';
    final job = line['job'] as Json?;
    final text = job == null ? line['text'] as String : _state(job);
    final done = job?['state'] == 'done';
    final sources = (job?['sources'] as List?)?.cast<Json>() ?? const [];
    final from = [if (line['by'] is String) line['by'] as String, if (line['pc'] == true) t('On my computer')].join(' · ');
    return Align(
      alignment: mine ? Alignment.centerRight : Alignment.centerLeft,
      child: Container(
        margin: const EdgeInsets.symmetric(vertical: 4),
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
        constraints: BoxConstraints(maxWidth: MediaQuery.sizeOf(context).width * .85),
        decoration: BoxDecoration(color: mine ? colors.primaryContainer : colors.surfaceContainerHighest, borderRadius: BorderRadius.circular(18)),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          if (from.isNotEmpty) Text(from, style: Theme.of(context).textTheme.labelSmall),
          SelectableText(text),
          for (final (at, one) in sources.indexed) Padding(padding: const EdgeInsets.only(top: 4), child: SelectableText('[${at + 1}] ${one['title']}\n${one['url']}', style: Theme.of(context).textTheme.bodySmall)),
          if (done)
            TextButton.icon(
              onPressed: () {
                Clipboard.setData(ClipboardData(text: text));
                app.say(t('Copied'));
              },
              icon: const Icon(Icons.copy, size: 16),
              label: Text(t('Copy')),
            ),
          if (job != null && ['open', 'going'].contains(job['state'])) TextButton.icon(onPressed: () => app.stop(job['id'] as String), icon: const Icon(Icons.stop, size: 16), label: Text(t('Stop'))),
        ]),
      ),
    );
  }

  String _state(Json job) => switch (job['state']) {
        'done' => job['result'] as String,
        'failed' => job['why'] as String,
        'stopped' => t('Stopped.'),
        'unsent' => t('Waits for the internet'),
        'going' => t('Working on it'),
        _ when job['for_name'] is String && job['for_name'] != '' => '${t('Waits for')} ${job['for_name']}. ${t('It begins there after your click.')}',
        _ => t(job['kind'] == 'pc' ? 'Please open your computer. I do it there after your click.' : 'Waits'),
      };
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

    return RefreshIndicator(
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
    );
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
  Widget build(BuildContext context) {
    final state = wait['state'];
    String text(String name) => wait[name] as String? ?? '';
    return Card(
      child: Padding(
        padding: const EdgeInsets.all(16),
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text('${t('To')}: ${text('to')}', style: Theme.of(context).textTheme.titleSmall),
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
              OutlinedButton(onPressed: () => app.decide(wait, false), child: Text(t('No'))),
            ]),
        ]),
      ),
    );
  }
}

class HelpersPage extends StatelessWidget {
  const HelpersPage(this.app, {super.key});
  final App app;

  @override
  Widget build(BuildContext context) {
    final helpers = app.store.all('helper');
    final results = app.store.all('result');
    void open(String title, Widget body) => Navigator.push(context, MaterialPageRoute<void>(builder: (_) => ListenableBuilder(listenable: app, builder: (_, _) => Scaffold(appBar: AppBar(title: Text(title)), body: SafeArea(child: body)))));
    return ListView(children: [
      if (helpers.isEmpty) Padding(padding: const EdgeInsets.all(24), child: Text(t('Your helpers from the computer are shown here.'))),
      for (final one in helpers)
        ListTile(leading: CircleAvatar(child: Text((one['name'] as String).characters.first)), title: Text(one['name'] as String), subtitle: Text(one['job'] as String, maxLines: 2, overflow: TextOverflow.ellipsis), onTap: () => open(one['name'] as String, HelperChat(app, one['id'] as String))),
      if (results.isNotEmpty) _head(context, 'Results'),
      for (final one in results)
        ListTile(leading: const Icon(Icons.article_outlined), title: Text(one['name'] as String), onTap: () => open(one['name'] as String, SingleChildScrollView(padding: const EdgeInsets.all(16), child: SelectableText(one['text'] as String)))),
    ]);
  }
}

class HelperChat extends StatelessWidget {
  const HelperChat(this.app, this.id, {super.key});
  final App app;
  final String id;

  @override
  Widget build(BuildContext context) {
    final jobs = app.store.all('job').where((one) => one['helper'] == id).toList()..sort((a, b) => (b['at'] as int).compareTo(a['at'] as int));
    return Column(children: [
      Expanded(
        child: ListView(reverse: true, padding: const EdgeInsets.all(12), children: [
          for (final one in jobs) ...[
            Bubble(app, {'who': 'mikuda', 'job': one}),
            Bubble(app, {'who': 'you', 'text': one['what']}),
          ]
        ]),
      ),
      AskLine(app, helper: id),
    ]);
  }
}

class SettingsPage extends StatelessWidget {
  const SettingsPage(this.app, {super.key});
  final App app;

  @override
  Widget build(BuildContext context) {
    final now = app.cloud?.now ?? const {};
    return ListView(children: [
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
      if (app.linked) ...[
        if (app.computers.isNotEmpty) ListTile(title: Text(t('My computers'), style: Theme.of(context).textTheme.titleMedium)),
        for (final one in app.computers) ListTile(leading: Icon(_sign(one)), title: Text(one['name'] as String), trailing: one['on'] == true && one['files'] == true ? TextButton.icon(icon: const Icon(Icons.folder_open), label: Text(t('Files')), onPressed: () => openFiles(context, app, one)) : Text(t(one['on'] == true ? 'On' : 'Off'))),
        if (now['limit'] != null) ListTile(title: Text(t('AI answers today')), trailing: Text('${now['asks']} / ${now['limit']}')),
        ListTile(leading: const Icon(Icons.stop_circle_outlined), title: Text(t('Stop all work')), onTap: app.stop),
        ListTile(leading: const Icon(Icons.link_off), title: Text(t('Unlink this phone')), onTap: () => _unlink(context)),
      ],
      ListTile(leading: const Icon(Icons.info_outline), title: Text(t('Libraries and their licences')), onTap: () => showLicensePage(context: context, applicationName: 'Mikuda')),
    ]);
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
