// An AI with the user's own key, for work on the phone itself. The key is in
// the phone's safe store and goes only to the address of its own AI.
import 'dart:async';
import 'dart:convert';
import 'dart:io';

import 'store.dart';

/// The same as `AIS` in src/cloud/mod.rs.
class Ai {
  const Ai(this.id, this.title, this.url, this.model, this.form);
  final String id, title, url, model, form;
}

const brains = [
  Ai('DEEPSEEK', 'DeepSeek', 'https://api.deepseek.com/chat/completions', 'deepseek-flash', 'openai'),
  Ai('OPENROUTER', 'OpenRouter', 'https://openrouter.ai/api/v1/chat/completions', 'openrouter/auto', 'openai'),
  Ai('CLAUDE', 'Claude', 'https://api.anthropic.com/v1/messages', 'claude-haiku-5-5', 'claude'),
  Ai('GEMINI', 'Gemini', 'https://generativelanguage.googleapis.com/v1beta/openai/chat/completions', 'gemini-flash-latest', 'openai'),
];

/// Something the user should read as it is.
class Plain implements Exception {
  Plain(this.why, {this.key = false});
  final String why;

  /// It is about the key or the money, so no other job would work either.
  final bool key;
}

/// The words for an AI, and its answer. The tests put a pretend one here.
typedef Think = Future<String> Function(Ai ai, String key, String words);

Future<String> askAi(Ai ai, String key, String words) async {
  final claude = ai.form == 'claude';
  final client = HttpClient()..connectionTimeout = const Duration(seconds: 15);
  try {
    final ask = await client.postUrl(Uri.parse(ai.url));
    // The key goes nowhere else.
    ask.followRedirects = false;
    ask.headers.contentType = ContentType.json;
    if (claude) {
      ask.headers
        ..set('x-api-key', key)
        ..set('anthropic-version', '2023-06-01');
    } else {
      ask.headers.set('authorization', 'Bearer $key');
    }
    ask.add(utf8.encode(jsonEncode({
      'model': ai.model,
      'max_tokens': 4000,
      'messages': [
        {'role': 'user', 'content': words}
      ]
    })));
    final answer = await ask.close().timeout(const Duration(seconds: 100));
    final text = await answer.transform(utf8.decoder).join().timeout(const Duration(seconds: 100));
    if (answer.statusCode == 401 || answer.statusCode == 403) {
      throw Plain('The AI does not accept its key.', key: true);
    }
    if (answer.statusCode == 402) {
      throw Plain('The AI says there is no money left on it.', key: true);
    }
    if (answer.statusCode != 200) {
      throw HttpException('the AI said ${answer.statusCode}');
    }
    final said = readAnswer(ai, jsonDecode(text) as Json);
    if (said.isEmpty) {
      throw const FormatException('no answer');
    }
    return said;
  } finally {
    client.close(force: true);
  }
}

String readAnswer(Ai ai, Json got) {
  final said = ai.form == 'claude' ? [for (final part in (got['content'] as List? ?? const [])) (part as Map)['text'] ?? ''].join() : ((got['choices'] as List?)?.firstOrNull as Map?)?['message']?['content'];
  return said is String ? said.trim() : '';
}
