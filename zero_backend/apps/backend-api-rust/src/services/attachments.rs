use crate::{
    clients::SupabaseStorageClient,
    error::{ApiError, ApiResult},
    guards::AuthenticatedActor,
    repositories::{
        AttachmentRepository, ConversationRepository, CreateAttachmentRecord, CreateMessageRecord,
        MessageRepository,
    },
    services::{
        access::{actor_message_identity, authorize_conversation_access},
        jobs::JobEnqueuer,
        sync_jobs::{BackgroundJob, BackgroundJobEnvelope},
    },
};
use rocket::fs::TempFile;
use serde_json::json;
use sha2::{Digest, Sha256};
use shared_config::SupabaseConfig;
use shared_domain::{Attachment, MessageType};
use std::sync::Arc;
use uuid::Uuid;

use super::messages::MessageEnvelope;

#[derive(Clone)]
pub struct AttachmentService {
    conversation_repository: ConversationRepository,
    message_repository: MessageRepository,
    attachment_repository: AttachmentRepository,
    storage_client: SupabaseStorageClient,
    supabase: SupabaseConfig,
    job_enqueuer: Arc<dyn JobEnqueuer>,
    sync_queue_name: String,
}

pub struct AttachmentUploadInput {
    pub conversation_id: Uuid,
    pub file_name: String,
    pub mime_type: String,
    pub bytes: Vec<u8>,
    pub body_text: Option<String>,
    pub client_message_id: Option<Uuid>,
}

#[derive(Debug, Clone)]
pub struct ResolvedAttachment {
    pub attachment: Attachment,
    pub signed_download_url: String,
}

impl AttachmentService {
    pub fn new(
        conversation_repository: ConversationRepository,
        message_repository: MessageRepository,
        attachment_repository: AttachmentRepository,
        storage_client: SupabaseStorageClient,
        supabase: SupabaseConfig,
        job_enqueuer: Arc<dyn JobEnqueuer>,
        sync_queue_name: String,
    ) -> Self {
        Self {
            conversation_repository,
            message_repository,
            attachment_repository,
            storage_client,
            supabase,
            job_enqueuer,
            sync_queue_name,
        }
    }

    pub async fn upload_attachment(
        &self,
        actor: &AuthenticatedActor,
        input: AttachmentUploadInput,
    ) -> ApiResult<MessageEnvelope> {
        validate_attachment_upload(
            &input.mime_type,
            input.bytes.len() as u64,
            &self.supabase.attachment_allowed_mime_types,
            self.supabase.attachment_max_size_bytes,
        )?;

        let conversation = self
            .conversation_repository
            .find_by_id(actor.shop_id, input.conversation_id)
            .await?
            .ok_or_else(|| {
                ApiError::NotFound(format!(
                    "conversation `{}` not found",
                    input.conversation_id
                ))
            })?;
        authorize_conversation_access(actor, &conversation)?;

        if conversation.status == shared_domain::ConversationStatus::Closed {
            return Err(ApiError::Conflict(
                "cannot upload attachments to a closed conversation".to_owned(),
            ));
        }

        let (sender_type, customer_id, operator_id) = actor_message_identity(actor)?;
        let message_id = Uuid::new_v4();
        let storage_path = build_storage_path(
            actor.shop_id,
            input.conversation_id,
            message_id,
            &input.file_name,
        );
        let checksum_sha256 = checksum_sha256(&input.bytes);

        self.storage_client
            .upload_object(
                &self.supabase.storage_bucket,
                &storage_path,
                input.bytes.clone(),
                &input.mime_type,
            )
            .await
            .map_err(|error| ApiError::DependencyUnavailable(error.to_string()))?;

        let authenticated_url = self
            .storage_client
            .authenticated_object_url(&self.supabase.storage_bucket, &storage_path)
            .map_err(|error| ApiError::DependencyUnavailable(error.to_string()))?;
        let signed_download_url = self
            .storage_client
            .create_signed_url(
                &self.supabase.storage_bucket,
                &storage_path,
                self.supabase.attachment_signed_url_ttl_seconds,
            )
            .await
            .map_err(|error| ApiError::DependencyUnavailable(error.to_string()))?;

        let attachment_payload = json!({
            "kind": "attachment",
            "storage_path": storage_path,
            "download_url": signed_download_url,
            "processing": {
                "status": "queued",
                "queued_at": chrono::Utc::now(),
            }
        });

        let message = self
            .message_repository
            .create(&CreateMessageRecord {
                id: Some(message_id),
                shop_id: actor.shop_id,
                conversation_id: input.conversation_id,
                customer_id,
                operator_id,
                sender_type,
                message_type: MessageType::Attachment,
                body_text: input.body_text,
                payload: json!({
                    "attachments": [{
                        "file_name": input.file_name,
                        "mime_type": input.mime_type,
                        "size_bytes": input.bytes.len(),
                        "storage_bucket": self.supabase.storage_bucket,
                        "storage_path": storage_path,
                    }]
                }),
                metadata: json!({}),
                client_message_id: input.client_message_id,
            })
            .await?;

        let attachment = self
            .attachment_repository
            .create(&CreateAttachmentRecord {
                shop_id: actor.shop_id,
                conversation_id: input.conversation_id,
                message_id,
                storage_provider: "supabase".to_owned(),
                storage_bucket: self.supabase.storage_bucket.clone(),
                storage_path: storage_path.clone(),
                public_url: Some(authenticated_url),
                file_name: input.file_name,
                mime_type: input.mime_type,
                size_bytes: input.bytes.len() as i64,
                width_px: None,
                height_px: None,
                checksum_sha256: Some(checksum_sha256),
                attachment_payload,
            })
            .await?;

        let job_envelope = BackgroundJobEnvelope::new(BackgroundJob::AttachmentProcessing {
            shop_id: actor.shop_id,
            conversation_id: input.conversation_id,
            message_id,
            attachment_id: attachment.id,
            storage_bucket: self.supabase.storage_bucket.clone(),
            storage_path: storage_path.clone(),
            mime_type: attachment.mime_type.clone(),
        });
        if let Err(error) = self
            .job_enqueuer
            .enqueue(
                &self.sync_queue_name,
                serde_json::to_value(&job_envelope).map_err(|serialization_error| {
                    ApiError::Internal(serialization_error.into())
                })?,
            )
            .await
        {
            tracing::error!(
                attachment_id = %attachment.id,
                error = %error,
                "failed to enqueue attachment_processing job"
            );
            sentry::capture_message(
                &format!(
                    "failed to enqueue attachment_processing for {}: {error}",
                    attachment.id
                ),
                sentry::Level::Warning,
            );
        }

        Ok(MessageEnvelope {
            message,
            attachments: vec![ResolvedAttachment {
                attachment,
                signed_download_url,
            }],
        })
    }

    pub async fn resolve_attachments(
        &self,
        attachments: Vec<Attachment>,
    ) -> ApiResult<Vec<ResolvedAttachment>> {
        let mut resolved = Vec::with_capacity(attachments.len());

        for attachment in attachments {
            let signed_download_url = self
                .storage_client
                .create_signed_url(
                    &attachment.storage_bucket,
                    &attachment.storage_path,
                    self.supabase.attachment_signed_url_ttl_seconds,
                )
                .await
                .map_err(|error| ApiError::DependencyUnavailable(error.to_string()))?;

            resolved.push(ResolvedAttachment {
                attachment,
                signed_download_url,
            });
        }

        Ok(resolved)
    }
}

pub fn validate_attachment_upload(
    mime_type: &str,
    size_bytes: u64,
    allowed_mime_types: &[String],
    max_size_bytes: u64,
) -> ApiResult<()> {
    if size_bytes == 0 {
        return Err(ApiError::validation("attachment file is empty"));
    }

    if size_bytes > max_size_bytes {
        return Err(ApiError::validation(format!(
            "attachment exceeds maximum allowed size of {max_size_bytes} bytes"
        )));
    }

    let allowed = allowed_mime_types
        .iter()
        .any(|candidate| mime_type_matches(candidate, mime_type));
    if !allowed {
        return Err(ApiError::validation(format!(
            "attachment mime type `{mime_type}` is not allowed"
        )));
    }

    Ok(())
}

pub fn read_temp_file_bytes(file: &TempFile<'_>) -> ApiResult<Vec<u8>> {
    let Some(path) = file.path() else {
        return Err(ApiError::validation(
            "uploaded file is not available on disk",
        ));
    };

    std::fs::read(path).map_err(|error| ApiError::Internal(error.into()))
}

pub fn sanitize_file_name(file_name: &str) -> String {
    let sanitized = file_name
        .chars()
        .map(|character| match character {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            other => other,
        })
        .collect::<String>();

    sanitized.trim().trim_matches('.').replace(' ', "_")
}

pub fn build_storage_path(
    shop_id: Uuid,
    conversation_id: Uuid,
    message_id: Uuid,
    file_name: &str,
) -> String {
    format!(
        "shops/{shop_id}/conversations/{conversation_id}/messages/{message_id}/{}",
        sanitize_file_name(file_name)
    )
}

fn mime_type_matches(allowed_mime_type: &str, candidate: &str) -> bool {
    if allowed_mime_type == candidate {
        return true;
    }

    if let Some(prefix) = allowed_mime_type.strip_suffix("/*") {
        return candidate.starts_with(&format!("{prefix}/"));
    }

    false
}

fn checksum_sha256(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    format!("{:x}", hasher.finalize())
}

#[cfg(test)]
mod tests {
    use super::{build_storage_path, sanitize_file_name, validate_attachment_upload};
    use crate::error::ApiError;
    use uuid::Uuid;

    #[test]
    fn attachment_metadata_persistence_fields_are_stable() {
        let shop_id = Uuid::parse_str("aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa").expect("shop");
        let conversation_id =
            Uuid::parse_str("bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb").expect("conversation");
        let message_id = Uuid::parse_str("cccccccc-cccc-cccc-cccc-cccccccccccc").expect("message");

        let path = build_storage_path(shop_id, conversation_id, message_id, "my image.png");

        assert_eq!(
            path,
            "shops/aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa/conversations/bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb/messages/cccccccc-cccc-cccc-cccc-cccccccccccc/my_image.png"
        );
    }

    #[test]
    fn validates_attachment_mime_type_and_size() {
        let allowed = vec!["image/*".to_owned(), "application/pdf".to_owned()];
        assert!(validate_attachment_upload("image/png", 1024, &allowed, 2048).is_ok());

        let error = validate_attachment_upload("video/mp4", 1024, &allowed, 2048)
            .expect_err("must reject mime");
        assert!(matches!(error, ApiError::Validation { .. }));
    }

    #[test]
    fn sanitizes_file_names() {
        assert_eq!(
            sanitize_file_name("../unsafe file?.png"),
            "_unsafe_file_.png"
        );
    }
}
