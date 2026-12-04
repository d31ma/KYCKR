import 'ProblemEntry.dart';

class Problem {
  final String title;
  final int status;
  final List<ProblemEntry> errors;

  const Problem(this.title, this.status, this.errors);
}
