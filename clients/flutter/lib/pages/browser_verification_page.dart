import 'dart:io';

import 'package:flutter/material.dart';
import 'package:flutter_inappwebview/flutter_inappwebview.dart';

import '../service/vault_service.dart';

class BrowserVerificationPage extends StatefulWidget {
  const BrowserVerificationPage({
    super.key,
    required this.url,
    required this.service,
  });

  final String url;
  final VaultService service;

  @override
  State<BrowserVerificationPage> createState() =>
      _BrowserVerificationPageState();
}

class _BrowserVerificationPageState extends State<BrowserVerificationPage> {
  bool _saving = false;

  String get _host => Uri.parse(widget.url).host;

  Future<void> _finish(InAppWebViewController controller) async {
    if (_saving) return;
    setState(() => _saving = true);

    final cookies = await CookieManager.instance().getCookies(
      url: WebUri(widget.url),
    );
    final agent = await controller.evaluateJavascript(
      source: 'navigator.userAgent',
    );
    final header = cookies.map((c) => '${c.name}=${c.value}').join('; ');

    if (!mounted) return;
    if (header.isEmpty || agent is! String) {
      setState(() => _saving = false);
      ScaffoldMessenger.of(
        context,
      ).showSnackBar(const SnackBar(content: Text('No cookies were set yet')));
      return;
    }

    await widget.service.storeSiteSession(
      host: _host,
      cookies: header,
      userAgent: agent,
    );
    if (mounted) Navigator.of(context).pop(true);
  }

  @override
  Widget build(BuildContext context) {
    late InAppWebViewController controller;

    return Scaffold(
      appBar: AppBar(
        title: Text(_host),
        actions: [
          TextButton(
            onPressed: _saving ? null : () => _finish(controller),
            child: const Text('Done'),
          ),
        ],
      ),
      body: InAppWebView(
        initialUrlRequest: URLRequest(url: WebUri(widget.url)),
        initialSettings: InAppWebViewSettings(javaScriptEnabled: true),
        onWebViewCreated: (created) => controller = created,
        onLoadStop: (created, url) async {
          final cookies = await CookieManager.instance().getCookies(
            url: WebUri(widget.url),
          );
          final cleared = cookies.any((c) => c.name == 'cf_clearance');
          if (cleared) await _finish(created);
        },
      ),
    );
  }
}

bool get browserVerificationAvailable =>
    Platform.isAndroid ||
    Platform.isIOS ||
    Platform.isMacOS ||
    Platform.isWindows;
