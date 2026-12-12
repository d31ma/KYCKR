class Handler:
    __label = "order"

    @staticmethod
    def GET(request):
        return {"label": Handler.__label}

    @staticmethod
    def DELETE():
        return {}
