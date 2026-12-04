open System.Threading.Tasks
open Models

[<Service>]
type OrderService() =
    [<Needs>]
    member val OrderClient : OrderClient = Unchecked.defaultof<OrderClient> with get, set

    member val Status : int = 0 with get, set
    member val Title : string = "" with get, set
    member val Mistakes : int = 0 with get, set

    member this.Send() : Task =
        task {
            do! this.Attempt()
        }

    member private this.Attempt() : Task =
        task {
            try
                let! _ = this.OrderClient.send(BehaviorJSON.Parse("{\"name\":\"\",\"level\":12}"))
                this.Record(BehaviorError("none"))
            with :? BehaviorError as error ->
                this.Record(error)
        }

    member private this.Record(failure: BehaviorError) : unit =
        let problem = TacMappingModels.errorBodyProblem failure
        this.Status <- failure.Status
        this.Title <- problem |> Option.map (fun found -> found.Title) |> Option.defaultValue ""
        this.Mistakes <- problem |> Option.map (fun found -> found.Errors.Length) |> Option.defaultValue 0
