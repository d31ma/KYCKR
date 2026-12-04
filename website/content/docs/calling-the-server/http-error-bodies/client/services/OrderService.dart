@Service
class OrderService {
  @Needs
  final OrderClient orderClient;
  int status = 0;
  String title = '';
  int mistakes = 0;

  Future<void> send() async {
    await _attempt();
  }

  Future<void> _attempt() async {
    try {
      await orderClient.send({'name': '', 'level': 12});
    } on BehaviorError catch (error) {
      _record(error);
    }
  }

  void _record(BehaviorError error) {
    status = BehaviorErrors.status(error);
    title = _titleOf(error);
    mistakes = _mistakesOf(error);
  }

  String _titleOf(BehaviorError error) => BehaviorErrors.body(error, tachyonReadModelProblem)?.title ?? '';

  int _mistakesOf(BehaviorError error) => BehaviorErrors.body(error, tachyonReadModelProblem)?.errors.length ?? 0;
}
