// The page of the live screen: the picture, how it is, Stop, and below it a
// line to ask Mikuda, or the keys while the phone controls the computer.
import 'package:flutter/material.dart';

import 'app.dart';
import 'look.dart';
import 'pad.dart';
import 'screens.dart';
import 'words.dart';

Future<void> openLook(BuildContext context, App app) async {
  final to = Navigator.of(context);
  final look = await app.see();
  if (look != null) {
    await to.push(MaterialPageRoute<void>(builder: (_) => LookPage(app)));
    app.looking?.end('');
    app.looking = null;
  }
}

class LookPage extends StatefulWidget {
  const LookPage(this.app, {super.key});
  final App app;
  @override
  State<LookPage> createState() => _LookPageState();
}

class _LookPageState extends State<LookPage> {
  int stopped = 0, tells = 0;
  bool trackpad = false, asks = false;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: widget.app,
        builder: (context, _) {
          final look = widget.app.looking;
          return look == null ? const Scaffold() : ListenableBuilder(listenable: look, builder: (context, _) => _page(context, look));
        },
      );

  Widget _page(BuildContext context, Look look) {
    final app = widget.app;
    if (look.stopped > stopped) {
      stopped = look.stopped;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (context.mounted) {
          ScaffoldMessenger.of(context).showSnackBar(SnackBar(content: Text(t('Stopped on the computer.'))));
        }
      });
    }
    if (look.tells > tells) {
      tells = look.tells;
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (context.mounted) {
          ScaffoldMessenger.of(context)
            ..clearSnackBars()
            ..showSnackBar(SnackBar(content: Text(t(look.told)), duration: const Duration(seconds: 3)));
        }
      });
    }
    final (mark, said) = look.over
        ? (Colors.grey, look.why)
        : !look.live
            ? (Colors.orange, 'Asking your computer')
            : look.state['asks'] == true
                ? (Colors.orange, 'Mikuda asks something there')
                : look.state['works'] == true
                    ? (Colors.green, 'Mikuda works')
                    : look.controls
                        ? (Colors.blue, 'You control it')
                    : (Colors.green, 'Live');
    final wide = MediaQuery.orientationOf(context) == Orientation.landscape;
    return Scaffold(
      backgroundColor: Colors.black,
      appBar: AppBar(
        toolbarHeight: wide ? 44 : null,
        title: Row(children: [
          Container(width: 8, height: 8, decoration: BoxDecoration(color: mark, shape: BoxShape.circle)),
          const SizedBox(width: 8),
          Flexible(child: Text(t(said), overflow: TextOverflow.ellipsis, style: Theme.of(context).textTheme.titleMedium)),
        ]),
        actions: [
          if (look.live && look.state['may'] != null)
            IconButton(
              tooltip: t(look.controls ? 'Stop controlling' : 'Control your computer'),
              isSelected: look.controls,
              icon: const Icon(Icons.touch_app_outlined),
              selectedIcon: const Icon(Icons.touch_app, color: Colors.blue),
              onPressed: app.control,
            ),
          if (look.controls)
            IconButton(
              tooltip: t(trackpad ? 'Touch the picture' : 'Use it as a trackpad'),
              icon: Icon(trackpad ? Icons.pan_tool_alt_outlined : Icons.mouse_outlined),
              onPressed: () => setState(() => trackpad = !trackpad),
            ),
          if (look.live && (look.state['screens'] as int? ?? 1) > 1) IconButton(tooltip: t('Next screen'), icon: const Icon(Icons.monitor), onPressed: look.next),
          if (look.live)
            Padding(
              padding: const EdgeInsets.only(right: 8),
              child: IconButton.filled(tooltip: t('Stop Mikuda'), style: IconButton.styleFrom(backgroundColor: Theme.of(context).colorScheme.error, foregroundColor: Theme.of(context).colorScheme.onError), icon: const Icon(Icons.stop), onPressed: look.stop),
            ),
        ],
      ),
      body: SafeArea(
        child: Column(children: [
          Expanded(child: Center(child: _middle(context, look))),
          // Sideways the picture gets all the room.
          if (look.controls && !asks)
            Keys(look, wide: wide, ask: () => setState(() => asks = true))
          else if (!wide) ...[
            if (look.controls) TextButton.icon(onPressed: () => setState(() => asks = false), icon: const Icon(Icons.keyboard_outlined), label: Text(t('Back to the keys'))),
            AskLine(app, first: 'pc'),
          ],
        ]),
      ),
    );
  }

  Widget _middle(BuildContext context, Look look) {
    Widget words(String text, [Widget? more]) => Padding(
          padding: const EdgeInsets.all(32),
          child: Column(mainAxisSize: MainAxisSize.min, children: [
            Text(t(text), textAlign: TextAlign.center, style: const TextStyle(color: Colors.white70)),
            if (more != null) ...[const SizedBox(height: 16), more],
          ]),
        );
    if (look.over) {
      return words(look.why, FilledButton(onPressed: widget.app.see, child: Text(t('Look again'))));
    }
    if (look.live && look.state['hidden'] == true) {
      final private = look.state['private'] == true;
      return words(private ? 'A private window is in front there, so nothing is shown.' : 'Your computer cannot show its screen just now.', private && look.controls ? FilledButton.tonal(onPressed: look.away, child: Text(t('Put that window away'))) : null);
    }
    return look.board.image == null ? const CircularProgressIndicator() : Pad(look, trackpad: trackpad);
  }
}

/// Keys that a phone has not, and a line for words. What is written here goes
/// to where the cursor is on the computer, and is kept nowhere.
class Keys extends StatefulWidget {
  const Keys(this.look, {required this.wide, required this.ask, super.key});
  final Look look;
  final bool wide;
  final VoidCallback ask;
  @override
  State<Keys> createState() => _KeysState();
}

class _KeysState extends State<Keys> {
  final text = TextEditingController();

  @override
  void dispose() {
    text.dispose();
    super.dispose();
  }

  void type() {
    widget.look.type(text.text);
    setState(text.clear);
  }

  @override
  Widget build(BuildContext context) {
    final cmd = widget.look.cmd;
    final keys = [
      ('Esc', 'esc'),
      ('Tab', 'tab'),
      ('Enter', 'enter'),
      ('Delete', 'backspace'),
      ('Left', 'left'),
      ('Right', 'right'),
      ('Up', 'up'),
      ('Down', 'down'),
      ('Copy', '$cmd+c'),
      ('Paste', '$cmd+v'),
      ('Undo', '$cmd+z'),
      ('Select all', '$cmd+a'),
      ('Save', '$cmd+s'),
      ('Switch app', cmd == 'ctrl' ? 'alt+tab' : '$cmd+tab'),
    ];
    // Not every phone's letters have these signs.
    const drawn = {'backspace': Icons.backspace_outlined, 'left': Icons.arrow_back, 'right': Icons.arrow_forward, 'up': Icons.arrow_upward, 'down': Icons.arrow_downward};
    return Material(
      elevation: 3,
      child: Padding(
        padding: const EdgeInsets.fromLTRB(12, 6, 12, 8),
        child: Column(mainAxisSize: MainAxisSize.min, children: [
          SizedBox(
            height: 44,
            child: ListView(scrollDirection: Axis.horizontal, children: [
              for (final (name, press) in keys) Padding(padding: const EdgeInsets.only(right: 6), child: ActionChip(tooltip: t(name), label: drawn[press] == null ? Text(t(name)) : Icon(drawn[press], size: 20, semanticLabel: t(name)), onPressed: () => widget.look.press(press))),
            ]),
          ),
          if (!widget.wide)
            Row(children: [
              Expanded(child: TextField(controller: text, minLines: 1, maxLines: 4, maxLength: 4000, autocorrect: false, onChanged: (_) => setState(() {}), decoration: InputDecoration(hintText: t('Type on the computer'), counterText: ''))),
              const SizedBox(width: 6),
              if (text.text.isEmpty)
                IconButton.filledTonal(tooltip: t('Ask Mikuda'), onPressed: widget.ask, icon: const Icon(Icons.auto_awesome_outlined))
              else
                IconButton.filled(tooltip: t('Type it there'), onPressed: type, icon: const Icon(Icons.keyboard_return)),
            ]),
        ]),
      ),
    );
  }
}
