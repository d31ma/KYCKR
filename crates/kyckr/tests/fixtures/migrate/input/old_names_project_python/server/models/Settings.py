from typing import Annotated

@configuration_properties({"path":"catalog"})
class Settings:
    size: Annotated[int, min(1), max(100)] = 20
    enabled: bool = False

