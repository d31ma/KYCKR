from models import ProductInput
from typing import Annotated

@service
class ValidationService:
    def accept(self, value: Annotated[ProductInput, check]):
        return value

