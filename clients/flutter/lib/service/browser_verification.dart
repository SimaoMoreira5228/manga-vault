class BrowserVerificationRequired implements Exception {
  BrowserVerificationRequired(this.url);

  final String url;

  String get host => Uri.tryParse(url)?.host ?? url;

  @override
  String toString() => '$host needs browser verification';
}

final _challengePattern = RegExp(r'browser verification required: (\S+)');

BrowserVerificationRequired? asVerificationRequired(Object error) {
  if (error is BrowserVerificationRequired) return error;

  final match = _challengePattern.firstMatch('$error');
  if (match == null) return null;
  return BrowserVerificationRequired(match.group(1)!);
}

typedef VerificationHandler = Future<bool> Function(String url);

class BrowserVerification {
  static VerificationHandler? handler;

  static final _inFlight = <String, Future<bool>>{};
  static final _declined = <String>{};

  static Future<bool> request(String url) {
    final host = Uri.tryParse(url)?.host ?? url;
    final show = handler;
    if (show == null || _declined.contains(host)) return Future.value(false);

    return _inFlight.putIfAbsent(host, () async {
      try {
        final solved = await show(url);
        if (!solved) _declined.add(host);
        return solved;
      } finally {
        _inFlight.remove(host);
      }
    });
  }

  static void forgetDeclined() => _declined.clear();
}

Future<T> runVerified<T>(
  Future<T> Function() action, {
  bool prompt = true,
  VerificationHandler? handler,
}) async {
  try {
    return await action();
  } catch (error) {
    final required = asVerificationRequired(error);
    if (required == null) rethrow;
    if (!prompt) throw required;

    final solved = await (handler ?? BrowserVerification.request)(required.url);
    if (!solved) throw required;
    return await action();
  }
}
