
class Middleware:
    @staticmethod
    def before(request):
        return (204, {"x-phase": "seen-" + request.get_method()}, "")

    @staticmethod
    def after(request):
        return (204, {"x-phase": "seen-" + request.get_method()}, "")
