// What the phone answers itself, with no internet, and where the rest goes.
import 'store.dart';
import 'when.dart';

final _banglaLetters = RegExp(r'[\u0980-\u09ff]');
bool isBangla(String text) => _banglaLetters.hasMatch(text);

/// Null when it is work for the computer or the cloud.
String? answerHere(Store store, String said, DateTime now) {
  final text = bn(said).toLowerCase().trim().replaceAll(RegExp(r'[?.!।]+$'), '');
  final bangla = isBangla(said);
  if (RegExp(bn(r"^(what time is it|what's the time|what is the time|time|কয়টা বাজে|এখন কয়টা বাজে)$")).hasMatch(text)) {
    final time = timeSaid(now.hour * 60 + now.minute);
    return bangla ? 'এখন $time।' : 'It is $time.';
  }
  if (RegExp(r"^(what day is it|what is the date|what's the date|what date is it|আজ কত তারিখ|আজ কী বার)( today)?$").hasMatch(text)) {
    final date = '${now.year}-${two(now.month)}-${two(now.day)}';
    return bangla ? 'আজ $date।' : 'It is ${const ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday', 'Sunday'][now.weekday - 1]}, $date.';
  }
  if (RegExp(r"^(what('s| is) (on )?(my )?(plan |tasks |list )?(for )?today|what do i have today|my tasks|my list|আজ কী কী আছে|আজকের কাজ|আমার কাজ)$").hasMatch(text)) {
    final open = store.openTasks().where((one) => one['day'] == null || (one['day'] as int) <= dayOf(now)).toList();
    if (open.isEmpty) {
      return bangla ? 'আজ কিছু নেই।' : 'Nothing for today.';
    }
    return [
      bangla ? 'আজ:' : 'Today:',
      for (final one in open) '• ${one['what']}${one['at'] == null ? '' : ', ${timeSaid(one['at'] as int)}'}'
    ].join('\n');
  }
  final wish = understand(said, now);
  if (wish != null) {
    if (secret(wish.what)) {
      return bangla ? 'এতে পাসওয়ার্ড বা কার্ড নম্বর আছে। আমি তা রাখি না।' : 'That has a password or a card number in it. I do not keep those.';
    }
    store.addTask(wish);
    final when = [if (wish.day != null) daySaid(wish.day!, now), if (wish.minute != null) timeSaid(wish.minute!)].join(', ');
    if (bangla) {
      return 'রাখলাম: ${wish.what}${when.isEmpty ? '' : ' ($when)'}';
    }
    return when.isEmpty ? 'Added: ${wish.what}' : '$when: ${wish.what}';
  }
  return null;
}

/// Which kind of job this is, for the row of kinds. The user can change it.
String kindOf(String said) {
  final text = said.toLowerCase();
  bool has(String words) => RegExp('\\b($words)\\b').hasMatch(text);
  if (has('research|find out|look up|compare') || said.contains('গবেষণা') || said.contains('খুঁজে বের')) {
    return 'research';
  }
  if (has('design|banner|logo|photoshop|figma|picture|image|website|code|app|open|file|folder|on my (computer|mac|pc)') || said.contains('ব্যানার') || said.contains('ডিজাইন')) {
    return 'pc';
  }
  if (has('campaign|marketing|sell|advert|slogan') || said.contains('বিজ্ঞাপন')) {
    return 'marketing';
  }
  if (has('plan|schedule for') || said.contains('পরিকল্পনা')) {
    return 'plan';
  }
  if (has('write|draft|post|caption|letter|script|story') || said.contains('লিখ') || said.contains('লেখো')) {
    return 'write';
  }
  return 'ask';
}
