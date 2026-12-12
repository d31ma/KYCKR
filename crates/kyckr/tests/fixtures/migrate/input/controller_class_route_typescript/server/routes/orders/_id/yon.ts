@Controller
export class OrderController {
  static GET() {
    return OrderController.found()
  }

  static DELETE() {
    return {}
  }

  static found() {
    return { found: true }
  }
}
