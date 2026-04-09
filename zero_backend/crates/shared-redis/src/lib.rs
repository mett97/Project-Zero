use anyhow::Result;
use redis::AsyncCommands;
use serde::{de::DeserializeOwned, Serialize};
use shared_config::RedisConfig;

#[derive(Clone)]
pub struct RedisStore {
    client: redis::Client,
}

impl RedisStore {
    pub fn connect(config: &RedisConfig) -> Result<Self> {
        Ok(Self {
            client: redis::Client::open(config.url.clone())?,
        })
    }

    pub async fn ready(&self) -> Result<()> {
        let mut connection = self.client.get_multiplexed_async_connection().await?;
        let _: String = redis::cmd("PING").query_async(&mut connection).await?;
        Ok(())
    }

    pub fn client(&self) -> &redis::Client {
        &self.client
    }

    pub async fn set_json_with_ttl<T>(&self, key: &str, value: &T, ttl_seconds: u64) -> Result<()>
    where
        T: Serialize,
    {
        let serialized = serde_json::to_string(value)?;
        let mut connection = self.client.get_multiplexed_async_connection().await?;
        let _: () = connection.set_ex(key, serialized, ttl_seconds).await?;
        Ok(())
    }

    pub async fn get_json<T>(&self, key: &str) -> Result<Option<T>>
    where
        T: DeserializeOwned,
    {
        let mut connection = self.client.get_multiplexed_async_connection().await?;
        let raw: Option<String> = connection.get(key).await?;
        raw.map(|value| serde_json::from_str(&value))
            .transpose()
            .map_err(Into::into)
    }

    pub async fn consume_json<T>(&self, key: &str) -> Result<Option<T>>
    where
        T: DeserializeOwned,
    {
        let mut connection = self.client.get_multiplexed_async_connection().await?;
        let raw: Option<String> = redis::cmd("GETDEL")
            .arg(key)
            .query_async(&mut connection)
            .await?;

        raw.map(|value| serde_json::from_str(&value))
            .transpose()
            .map_err(Into::into)
    }

    pub async fn enqueue_json<T>(&self, queue_name: &str, payload: &T) -> Result<()>
    where
        T: Serialize,
    {
        let serialized = serde_json::to_string(payload)?;
        let mut connection = self.client.get_multiplexed_async_connection().await?;
        let _: usize = connection.rpush(queue_name, serialized).await?;
        Ok(())
    }

    pub async fn dequeue_json<T>(&self, queue_names: &[String]) -> Result<Option<T>>
    where
        T: DeserializeOwned,
    {
        self.dequeue_json_from_queues(queue_names)
            .await
            .map(|value| value.map(|(_, payload)| payload))
    }

    pub async fn dequeue_json_from_queues<T>(
        &self,
        queue_names: &[String],
    ) -> Result<Option<(String, T)>>
    where
        T: DeserializeOwned,
    {
        let mut connection = self.client.get_multiplexed_async_connection().await?;

        for queue_name in queue_names {
            let raw: Option<String> = connection.lpop(queue_name, None).await?;
            if let Some(raw) = raw {
                let payload = serde_json::from_str(&raw)?;
                return Ok(Some((queue_name.clone(), payload)));
            }
        }

        Ok(None)
    }

    pub async fn enqueue_delayed_json<T>(
        &self,
        queue_name: &str,
        score_millis: i64,
        payload: &T,
    ) -> Result<()>
    where
        T: Serialize,
    {
        let serialized = serde_json::to_string(payload)?;
        let mut connection = self.client.get_multiplexed_async_connection().await?;
        let _: usize = redis::cmd("ZADD")
            .arg(delayed_queue_key(queue_name))
            .arg(score_millis)
            .arg(serialized)
            .query_async(&mut connection)
            .await?;
        Ok(())
    }

    pub async fn promote_due_jobs(
        &self,
        queue_name: &str,
        now_millis: i64,
        limit: usize,
    ) -> Result<usize> {
        let delayed_key = delayed_queue_key(queue_name);
        let mut connection = self.client.get_multiplexed_async_connection().await?;
        let due_items: Vec<String> = redis::cmd("ZRANGEBYSCORE")
            .arg(&delayed_key)
            .arg("-inf")
            .arg(now_millis)
            .arg("LIMIT")
            .arg(0)
            .arg(limit)
            .query_async(&mut connection)
            .await?;

        let mut promoted = 0usize;
        for raw in due_items {
            let removed: i32 = redis::cmd("ZREM")
                .arg(&delayed_key)
                .arg(&raw)
                .query_async(&mut connection)
                .await?;

            if removed > 0 {
                let _: usize = connection.rpush(queue_name, &raw).await?;
                promoted += 1;
            }
        }

        Ok(promoted)
    }

    pub async fn push_dead_letter_json<T>(&self, queue_name: &str, payload: &T) -> Result<()>
    where
        T: Serialize,
    {
        let serialized = serde_json::to_string(payload)?;
        let mut connection = self.client.get_multiplexed_async_connection().await?;
        let _: usize = connection
            .rpush(dead_letter_queue_key(queue_name), serialized)
            .await?;
        Ok(())
    }

    pub async fn trim_list(&self, key: &str, max_entries: isize) -> Result<()> {
        if max_entries <= 0 {
            return Ok(());
        }

        let mut connection = self.client.get_multiplexed_async_connection().await?;
        let _: () = redis::cmd("LTRIM")
            .arg(key)
            .arg(-(max_entries))
            .arg(-1)
            .query_async(&mut connection)
            .await?;
        Ok(())
    }

    pub async fn delete(&self, key: &str) -> Result<()> {
        let mut connection = self.client.get_multiplexed_async_connection().await?;
        let _: usize = connection.del(key).await?;
        Ok(())
    }

    pub async fn delete_many(&self, keys: &[String]) -> Result<()> {
        if keys.is_empty() {
            return Ok(());
        }

        let mut connection = self.client.get_multiplexed_async_connection().await?;
        let _: usize = connection.del(keys).await?;
        Ok(())
    }

    pub async fn increment(&self, key: &str) -> Result<i64> {
        let mut connection = self.client.get_multiplexed_async_connection().await?;
        let value: i64 = connection.incr(key, 1).await?;
        Ok(value)
    }

    pub async fn increment_with_ttl(&self, key: &str, ttl_seconds: u64) -> Result<i64> {
        let mut connection = self.client.get_multiplexed_async_connection().await?;
        let value: i64 = connection.incr(key, 1).await?;
        if value == 1 {
            let _: bool = connection.expire(key, ttl_seconds as i64).await?;
        }
        Ok(value)
    }

    pub async fn get_i64(&self, key: &str) -> Result<Option<i64>> {
        let mut connection = self.client.get_multiplexed_async_connection().await?;
        let value: Option<i64> = connection.get(key).await?;
        Ok(value)
    }

    pub async fn set_string_with_ttl(
        &self,
        key: &str,
        value: &str,
        ttl_seconds: u64,
    ) -> Result<()> {
        let mut connection = self.client.get_multiplexed_async_connection().await?;
        let _: () = connection.set_ex(key, value, ttl_seconds).await?;
        Ok(())
    }

    pub async fn set_if_absent_with_ttl(
        &self,
        key: &str,
        value: &str,
        ttl_seconds: u64,
    ) -> Result<bool> {
        let mut connection = self.client.get_multiplexed_async_connection().await?;
        let response: Option<String> = redis::cmd("SET")
            .arg(key)
            .arg(value)
            .arg("NX")
            .arg("EX")
            .arg(ttl_seconds)
            .query_async(&mut connection)
            .await?;
        Ok(response.is_some())
    }

    pub async fn exists(&self, key: &str) -> Result<bool> {
        let mut connection = self.client.get_multiplexed_async_connection().await?;
        let exists: bool = connection.exists(key).await?;
        Ok(exists)
    }
}

pub fn delayed_queue_key(queue_name: &str) -> String {
    format!("worker:delayed:{queue_name}")
}

pub fn dead_letter_queue_key(queue_name: &str) -> String {
    format!("worker:dlq:{queue_name}")
}
