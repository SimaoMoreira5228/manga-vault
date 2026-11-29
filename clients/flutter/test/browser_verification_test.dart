import 'package:flutter_test/flutter_test.dart';
import 'package:manga_vault/service/browser_verification.dart';

void main() {
  test('a plugin challenge message is recognised with its url', () {
    final error = Exception(
      'browser verification required: https://site.example/novel/1',
    );

    final required = asVerificationRequired(error);

    expect(required, isNotNull);
    expect(required!.url, 'https://site.example/novel/1');
    expect(required.host, 'site.example');
  });

  test('unrelated errors are not treated as challenges', () {
    expect(asVerificationRequired(Exception('HTTP 500')), isNull);
  });

  test('a solved challenge retries the action once', () async {
    var calls = 0;

    final value = await runVerified<int>(
      () async {
        calls++;
        if (calls == 1) {
          throw Exception('browser verification required: https://a.example/');
        }
        return 42;
      },
      handler: (_) async => true,
    );

    expect(value, 42);
    expect(calls, 2);
  });

  test('a declined challenge surfaces as a typed error', () async {
    final result = runVerified<int>(
      () async =>
          throw Exception('browser verification required: https://a.example/'),
      handler: (_) async => false,
    );

    await expectLater(result, throwsA(isA<BrowserVerificationRequired>()));
  });

  test('prompting can be disabled for background browsing', () async {
    var asked = false;

    final result = runVerified<int>(
      () async =>
          throw Exception('browser verification required: https://a.example/'),
      prompt: false,
      handler: (_) async {
        asked = true;
        return true;
      },
    );

    await expectLater(result, throwsA(isA<BrowserVerificationRequired>()));
    expect(asked, isFalse);
  });
}
