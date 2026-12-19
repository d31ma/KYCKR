@Test(GreetingTestSetup, {"partition":"tests"})
export default class GreetingControllerTest {
  async testGetGreetingSaysHello(): Promise<void> {
    const controller = this.construct(GreetingController)
    const greeting = controller.getGreeting()
    Assert.equals('Hello from the server', greeting.message)
  }
}
