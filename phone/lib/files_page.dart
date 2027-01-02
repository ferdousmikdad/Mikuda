// The page for the files of one computer.
import 'package:flutter/material.dart';

import 'app.dart';
import 'files.dart';
import 'store.dart';
import 'words.dart';

Future<void> openFiles(BuildContext context, App app, Json computer) async {
  final to = Navigator.of(context);
  final files = await app.filesOf(computer);
  if (files != null) {
    await to.push(MaterialPageRoute<void>(builder: (_) => FilesPage(app, files)));
    app.closeFiles();
  }
}

String sizeOf(int bytes) => switch (bytes) {
      < 1000 => '$bytes B',
      < 1000000 => '${(bytes / 1e3).round()} KB',
      < 1000000000 => '${(bytes / 1e6).toStringAsFixed(1)} MB',
      _ => '${(bytes / 1e9).toStringAsFixed(2)} GB',
    };

class FilesPage extends StatefulWidget {
  const FilesPage(this.app, this.files, {super.key});
  final App app;
  final Files files;
  @override
  State<FilesPage> createState() => _FilesPageState();
}

class _FilesPageState extends State<FilesPage> {
  final text = TextEditingController();
  Files get files => widget.files;

  @override
  void dispose() {
    text.dispose();
    super.dispose();
  }

  void tell(String words) {
    if (mounted) {
      ScaffoldMessenger.of(context)
        ..clearSnackBars()
        ..showSnackBar(SnackBar(content: Text(words)));
    }
  }

  Future<void> bring(Json one) async {
    final name = await widget.app.bringFile(files, one);
    if (name != null) {
      tell('$name: ${t('It is in Downloads, Mikuda.')}');
    }
  }

  Future<void> send() async {
    final name = await widget.app.sendFile(files);
    if (name != null) {
      tell('$name: ${t('It is there now, in Downloads, From my devices.')}');
    }
  }

  Future<void> rename(Json one) async {
    final name = TextEditingController(text: one['name'] as String);
    final said = await showDialog<String>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(t('Rename')),
        content: TextField(controller: name, autofocus: true),
        actions: [TextButton(onPressed: () => Navigator.pop(context), child: Text(t('Cancel'))), FilledButton(onPressed: () => Navigator.pop(context, name.text.trim()), child: Text(t('Save')))],
      ),
    );
    if (said != null && said.isNotEmpty && said != one['name']) {
      await files.change({'op': 'rename', 'path': one['path'], 'name': said});
    }
  }

  Future<void> bin(Json one) async {
    final sure = await showDialog<bool>(
      context: context,
      builder: (context) => AlertDialog(
        title: Text(t('Delete this on your computer?')),
        content: Text('${one['name']}\n\n${t('It goes to the Recycle Bin or Trash there.')}'),
        actions: [TextButton(onPressed: () => Navigator.pop(context, false), child: Text(t('Cancel'))), FilledButton(onPressed: () => Navigator.pop(context, true), child: Text(t('Delete')))],
      ),
    );
    if (sure == true) {
      await files.change({'op': 'bin', 'path': one['path']});
    }
  }

  Widget row(Json one) {
    final folder = one['folder'] == true;
    final time = DateTime.fromMillisecondsSinceEpoch((one['time'] as int? ?? 0) * 1000);
    // The shared folders themselves stay as they are.
    final changes = files.full && (files.path != null || files.word != null);
    return ListTile(
      leading: Icon(folder ? Icons.folder : Icons.insert_drive_file_outlined),
      title: Text(one['name'] as String),
      subtitle: folder ? null : Text('${sizeOf(one['size'] as int? ?? 0)} · ${time.year}-${'${time.month}'.padLeft(2, '0')}-${'${time.day}'.padLeft(2, '0')}'),
      onTap: files.busy ? null : () => folder ? files.go(one['path'] as String) : bring(one),
      trailing: Row(mainAxisSize: MainAxisSize.min, children: [
        if (!folder) IconButton(tooltip: t('Bring it here'), icon: const Icon(Icons.download), onPressed: () => bring(one)),
        if (changes)
          PopupMenuButton<VoidCallback>(
            tooltip: t('More'),
            onSelected: (does) => does(),
            itemBuilder: (_) => [
              if (!folder) PopupMenuItem(value: () => files.change({'op': 'open', 'path': one['path']}), child: Text(t('Open it there'))),
              PopupMenuItem(value: () => rename(one), child: Text(t('Rename'))),
              PopupMenuItem(value: () => bin(one), child: Text(t('Delete'))),
            ],
          ),
      ]),
    );
  }

  Widget way(Going one) => ListTile(
        dense: true,
        leading: Icon(one.comes ? Icons.south : Icons.north),
        title: Text(one.name, maxLines: 1, overflow: TextOverflow.ellipsis),
        subtitle: one.over ? Text(t(one.why.isEmpty ? 'Done' : one.why)) : LinearProgressIndicator(value: one.size == 0 ? null : one.done / one.size),
        trailing: one.over ? null : IconButton(tooltip: t('Stop'), icon: const Icon(Icons.stop), onPressed: () => one.stops = true),
      );

  Widget _locked() => Scaffold(
        appBar: AppBar(title: Text(files.computer['name'] as String)),
        body: Center(child: FilledButton.icon(onPressed: widget.app.unlockFiles, icon: const Icon(Icons.lock_open), label: Text(t('Show the files again')))),
      );

  @override
  Widget build(BuildContext context) => ListenableBuilder(
        listenable: files,
        builder: (context, _) => files.locked ? _locked() : Scaffold(
          appBar: AppBar(
            title: Text(files.computer['name'] as String),
            actions: [IconButton(tooltip: t('Send a file there'), icon: const Icon(Icons.upload_file), onPressed: send)],
            bottom: PreferredSize(preferredSize: const Size.fromHeight(4), child: files.busy ? const LinearProgressIndicator() : const SizedBox(height: 4)),
          ),
          body: SafeArea(
            child: Column(children: [
              Padding(
                padding: const EdgeInsets.fromLTRB(12, 4, 12, 4),
                child: TextField(
                  controller: text,
                  textInputAction: TextInputAction.search,
                  decoration: InputDecoration(hintText: t('Find by name'), prefixIcon: const Icon(Icons.search)),
                  onSubmitted: (what) => what.trim().isEmpty ? files.start() : files.find(what.trim()),
                ),
              ),
              for (final one in files.going.take(3)) way(one),
              if (files.path != null || files.word != null)
                ListTile(
                  dense: true,
                  leading: const Icon(Icons.arrow_upward),
                  title: Text(files.word ?? files.path!, maxLines: 1, overflow: TextOverflow.ellipsis),
                  onTap: files.busy ? null : () => files.word == null && files.up != null ? files.go(files.up!) : files.start(),
                ),
              if (files.why.isNotEmpty) Padding(padding: const EdgeInsets.all(16), child: Column(children: [Text(t(files.why), textAlign: TextAlign.center), TextButton(onPressed: files.start, child: Text(t('Try again')))])),
              Expanded(
                child: files.all.isEmpty && files.why.isEmpty
                    ? Center(child: Text(t(files.busy ? 'Asking your computer' : 'Nothing is here.')))
                    : ListView.builder(
                        itemCount: files.all.length + (files.more ? 1 : 0),
                        itemBuilder: (_, at) => at < files.all.length ? row(files.all[at]) : ListTile(title: Text(t('There is more. Find it by its name.'))),
                      ),
              ),
            ]),
          ),
        ),
      );
}
