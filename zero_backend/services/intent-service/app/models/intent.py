from __future__ import annotations

from typing import Literal
from uuid import UUID

from pydantic import BaseModel, Field, model_validator

IntentLabel = Literal[
    "size_request",
    "material_question",
    "gift_search",
    "generic_product_discovery",
    "availability_question",
    "product_comparison",
]


class ConversationMessageInput(BaseModel):
    sender_type: Literal["customer", "operator", "system", "ai"] = "customer"
    message_type: Literal["text", "attachment", "product_cards", "system_event"] = "text"
    body_text: str | None = None
    payload: dict = Field(default_factory=dict)


class IntentAnalysisRequest(BaseModel):
    conversation_id: UUID | None = None
    shop_id: UUID | None = None
    customer_id: UUID | None = None
    message_id: UUID | None = None
    message: str | None = None
    messages: list[ConversationMessageInput] = Field(default_factory=list)
    locale: str | None = None

    @model_validator(mode="after")
    def validate_has_text(self) -> "IntentAnalysisRequest":
        if self.message:
            return self

        for message in self.messages:
            if message.body_text and message.body_text.strip():
                return self

        if self.shop_id and (self.conversation_id or self.message_id or self.customer_id):
            return self

        raise ValueError(
            "either `message`, at least one message body_text, or resolvable database context is required"
        )


class ExtractedSignals(BaseModel):
    size_tokens: list[str] = Field(default_factory=list)
    material_tokens: list[str] = Field(default_factory=list)
    gift_terms: list[str] = Field(default_factory=list)
    recipient_terms: list[str] = Field(default_factory=list)
    occasion_terms: list[str] = Field(default_factory=list)
    availability_terms: list[str] = Field(default_factory=list)
    comparison_terms: list[str] = Field(default_factory=list)
    discovery_terms: list[str] = Field(default_factory=list)
    question_terms: list[str] = Field(default_factory=list)
    mentioned_entities: list[str] = Field(default_factory=list)


class IntentScore(BaseModel):
    intent: IntentLabel
    score: float
    confidence: float
    matched_signals: list[str] = Field(default_factory=list)


class IntentAnalysisResponse(BaseModel):
    primary_intent: IntentLabel
    confidence: float
    normalized_text: str
    ranked_intents: list[IntentScore]
    extracted_signals: ExtractedSignals
