import models.Problem

@Service
class OrderService {
    @Needs
    private val orderClient: OrderClient
    var status: Int = 0
    var title: String = ""
    var mistakes: Int = 0

    suspend fun send() {
        attempt()
    }

    private suspend fun attempt() {
        try {
            orderClient.send(mapOf("name" to "", "level" to 12))
        } catch (error: Behaviors.Failure) {
            record(error)
        }
    }

    private fun record(error: Behaviors.Failure) {
        val problem = Behaviors.errorBody<Problem>(error)
        status = error.status
        title = titleOf(problem)
        mistakes = mistakesOf(problem)
    }

    private fun titleOf(problem: Problem?): String {
        return problem?.title ?: ""
    }

    private fun mistakesOf(problem: Problem?): Int {
        return problem?.errors?.size ?: 0
    }
}
