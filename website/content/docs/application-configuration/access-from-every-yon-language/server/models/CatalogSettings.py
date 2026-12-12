from typing import Annotated
import json
import os

@settings({"path":"catalog"})
class CatalogSettings:
    pageSize: Annotated[int, min(1), max(100)] = 20
