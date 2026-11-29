import 'dart:convert';

class RemoteApiException implements Exception {
  RemoteApiException(
    this.statusCode,
    this.message, {
    this.code,
    this.retryAfterSeconds,
  });

  final int statusCode;
  final String message;
  final String? code;
  final int? retryAfterSeconds;

  @override
  String toString() => message;
}

const notAServerMessage =
    "That address didn't answer like a Manga Vault server. If it's your "
    'website, use the API address the website talks to instead.';

RemoteApiException decodeRemoteApiException({
  required int statusCode,
  required String body,
  required String fallbackMessage,
  String? retryAfterHeader,
}) {
  Object? decoded;
  try {
    decoded = jsonDecode(body);
  } on FormatException {
    decoded = null;
  }
  final payload = decoded is Map<String, dynamic> ? decoded : const {};
  final error = payload['error'];
  final code = payload['code'];
  final looksLikeAWebsite =
      decoded is! Map<String, dynamic> &&
      (statusCode == 404 || statusCode == 405 || statusCode < 400);
  return RemoteApiException(
    statusCode,
    error is String
        ? error
        : looksLikeAWebsite
        ? notAServerMessage
        : fallbackMessage,
    code: code is String ? code : null,
    retryAfterSeconds: int.tryParse(retryAfterHeader ?? ''),
  );
}
