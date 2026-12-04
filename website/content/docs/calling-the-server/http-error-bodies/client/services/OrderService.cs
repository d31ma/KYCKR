[Service]
public sealed class OrderService
{
    [Needs]
    private readonly OrderClient _orderClient;

    public int Status = 0;
    public string Title = "";
    public int Mistakes = 0;

    public async System.Threading.Tasks.Task send()
    {
        var failure = await Attempt();
        failure.TryReadBody(out Models.Problem problem);
        Status = failure.Status;
        Title = TitleOf(problem);
        Mistakes = MistakesOf(problem);
    }

    private async System.Threading.Tasks.Task<BehaviorError> Attempt()
    {
        try
        {
            await _orderClient.send(BehaviorJSON.Parse("{\"name\":\"\",\"level\":12}"));
            return new BehaviorError("none");
        }
        catch (BehaviorError error)
        {
            return error;
        }
    }

    private static string TitleOf(Models.Problem problem)
    {
        return problem?.Title ?? "";
    }

    private static int MistakesOf(Models.Problem problem)
    {
        return problem?.Errors?.Length ?? 0;
    }
}
