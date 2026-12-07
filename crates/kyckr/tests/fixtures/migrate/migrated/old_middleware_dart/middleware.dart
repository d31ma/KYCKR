import 'package:shelf/shelf.dart';

class Middleware {
  Response before(Request request) =>
      Response(204, headers: {'x-phase': 'seen-${request.method}'});

  Response after(Request request) =>
      Response(204, headers: {'x-phase': 'seen-${request.method}'});
}
