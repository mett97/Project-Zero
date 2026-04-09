from __future__ import annotations

import uvicorn
from fastapi import FastAPI

from app.bootstrap import create_app
from app.config import get_settings


app = create_app()


if __name__ == "__main__":
    settings = get_settings()
    uvicorn.run(
        app,
        host=settings.service_host,
        port=settings.service_port,
        log_config=None,
    )
