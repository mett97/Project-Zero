ALTER TABLE public.ai_requests
    ADD COLUMN IF NOT EXISTS error_message TEXT;
