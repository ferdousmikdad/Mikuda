// The page of the live screen: the picture, how it is, Stop, and a line to
// ask for something on the computer.
import 'package:flutter/material.dart';

import 'app.dart';
import 'look.dart';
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
  int stopped = 0;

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
    final (mark, said) = look.over
        ? (Colors.grey, look.why)
        : !look.live
            ? (Colors.orange, 'Asking your computer')
            : look.state['asks'] == true
                ? (Colors.orange, 'Mikuda asks something there')
                : look.state['works'] == true
                    ? (Colors.green, 'Mikuda works')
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
          if (!wide) AskLine(app, first: 'pc'),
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
      return words(look.state['private'] == true ? 'A private window is in front there, so nothing is shown.' : 'Your computer cannot show its screen just now.');
    }
    final picture = look.picture;
    if (picture == null) {
      return const CircularProgressIndicator();
    }
    return InteractiveViewer(maxScale: 6, child: Image.memory(picture, gaplessPlayback: true, fit: BoxFit.contain, errorBuilder: (_, _, _) => const SizedBox()));
  }
}
