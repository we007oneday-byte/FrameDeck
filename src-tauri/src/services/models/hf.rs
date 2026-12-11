//! HuggingFace 公开 API（经镜像端点访问）。
//!
//! 实测（2026-12）：`huggingface.co` 在本机直连超时，`hf-mirror.com` 的
//! `/api/models` 与 `/api/models/{repo}?blobs=true` 均可正常返回，
//! 权重下载地址为 `{endpoint}/{repo}/resolve/main/{path}`。
//! 端点因此做成可配置项，默认指向镜像，用户可改回官方域名。

use serde_json::Value;

use crate::domain::model::{ModelDetail, ModelFile, ModelSummary, ModelSource};
use crate::errors::AppError;

use super::http;

pub const DEFAULT_ENDPOINT: &str = "https://hf-mirror.com";

/// 搜索模型。`sort=downloads` 让结果按下载量排序，避免默认顺序里全是冷门仓库。
pub fn search(
    client: &http::CurlClient,
    endpoint: &str,
    token: Option<&str>,
    query: &str,
    limit: usize,
) -> Result<Vec<ModelSummary>, AppError> {
    let url = format!(
        "{}/api/models?search={}&limit={}&sort=downloads&direction=-1",
        endpoint.trim_end_matches('/'),
        http::encode_query(query),
        limit
    );
    let value = client.get_json(&url, token, "HuggingFace 模型搜索")?;
    Ok(parse_search(&value))
}

/// 模型详情：`blobs=true` 才会带上每个文件的真实体积。
pub fn detail(
    client: &http::CurlClient,
    endpoint: &str,
    token: Option<&str>,
    repo: &str,
) -> Result<ModelDetail, AppError> {
    let url = format!(
        "{}/api/models/{repo}?blobs=true",
        endpoint.trim_end_matches('/')
    );
    let value = client.get_json(&url, token, "HuggingFace 模型详情")?;
    let mut detail = parse_detail(&value, repo)?;
    detail.web_url = format!("{}/{repo}", endpoint.trim_end_matches('/'));
    Ok(detail)
}

/// 权重下载直链。
pub fn resolve_url(endpoint: &str, repo: &str, path: &str) -> String {
    format!(
        "{}/{repo}/resolve/main/{path}",
        endpoint.trim_end_matches('/')
    )
}

pub fn parse_search(value: &Value) -> Vec<ModelSummary> {
    let Some(items) = value.as_array() else {
        return Vec::new();
    };

    items
        .iter()
        .filter_map(|item| {
            let repo_id = item.get("id")?.as_str()?.to_string();
            let display_name = item
                .get("modelId")
                .and_then(Value::as_str)
                .unwrap_or(&repo_id)
                .to_string();
            let tags = string_list(item.get("tags"));
            Some(ModelSummary {
                source: ModelSource::HuggingFace,
                display_name,
                repo_id,
                task: item
                    .get("pipeline_tag")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                downloads: item.get("downloads").and_then(Value::as_u64),
                likes: item.get("likes").and_then(Value::as_u64),
                license: tag_value(&tags, "license:"),
                tags,
                updated_at: item
                    .get("lastModified")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                gated: item
                    .get("gated")
                    .map(|v| v.as_bool().unwrap_or(!v.is_null()))
                    .unwrap_or(false),
                private: item
                    .get("private")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            })
        })
        .collect()
}

pub fn parse_detail(value: &Value, requested_repo: &str) -> Result<ModelDetail, AppError> {
    let repo_id = value
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or(requested_repo)
        .to_string();

    let tags = string_list(value.get("tags"));
    let files: Vec<ModelFile> = value
        .get("siblings")
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| {
                    let path = item.get("rfilename")?.as_str()?.to_string();
                    let lfs_size = item
                        .get("lfs")
                        .and_then(|lfs| lfs.get("size"))
                        .and_then(Value::as_u64);
                    Some(ModelFile {
                        path,
                        size_bytes: item.get("size").and_then(Value::as_u64).or(lfs_size),
                        is_lfs: item.get("lfs").is_some(),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    // 只有全部文件都有体积时才给出合计，避免给出偏小的错误数字
    let total_size_bytes = if !files.is_empty() && files.iter().all(|f| f.size_bytes.is_some()) {
        Some(files.iter().filter_map(|f| f.size_bytes).sum())
    } else {
        None
    };

    let license = tag_value(&tags, "license:").or_else(|| {
        value
            .get("cardData")
            .and_then(|c| c.get("license"))
            .and_then(Value::as_str)
            .map(str::to_string)
    });

    Ok(ModelDetail {
        source: ModelSource::HuggingFace,
        display_name: repo_id.clone(),
        repo_id,
        description: None,
        task: value
            .get("pipeline_tag")
            .and_then(Value::as_str)
            .map(str::to_string),
        license,
        tags,
        downloads: value.get("downloads").and_then(Value::as_u64),
        likes: value.get("likes").and_then(Value::as_u64),
        updated_at: value
            .get("lastModified")
            .and_then(Value::as_str)
            .map(str::to_string),
        total_size_bytes,
        files,
        web_url: String::new(),
        local_dir: None,
        local_size_bytes: None,
    })
}

fn string_list(value: Option<&Value>) -> Vec<String> {
    value
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(|item| item.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

fn tag_value(tags: &[String], prefix: &str) -> Option<String> {
    tags.iter()
        .find_map(|tag| tag.strip_prefix(prefix).map(str::to_string))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEARCH_BODY: &str = r#"[
        {"id":"Wan-AI/Wan2.2-TI2V-5B","modelId":"Wan-AI/Wan2.2-TI2V-5B","likes":1149,
         "downloads":20553,"pipeline_tag":"text-to-video","gated":false,"private":false,
         "tags":["wan2.2","license:apache-2.0"],"lastModified":"2025-07-18T09:35:44.000Z"},
        {"id":"Comfy-Org/Wan-2.2","modelId":"Comfy-Org/Wan-2.2","likes":1074,"downloads":12928971,
         "pipeline_tag":"image-to-video","gated":"manual","tags":["comfyui"]}
    ]"#;

    const DETAIL_BODY: &str = r#"{
        "id":"Wan-AI/Wan2.2-T2V-A14B","downloads":7807,"likes":659,
        "pipeline_tag":"text-to-video","lastModified":"2025-08-07T09:43:34.000Z",
        "tags":["wan2.2","license:apache-2.0"],
        "siblings":[
            {"rfilename":".gitattributes","size":1807},
            {"rfilename":"Wan2.1_VAE.pth","size":507609880,"lfs":{"size":507609880,"sha256":"ab"}}
        ]
    }"#;

    #[test]
    fn search_parses_real_shape() {
        let value: Value = serde_json::from_str(SEARCH_BODY).unwrap();
        let items = parse_search(&value);
        assert_eq!(items.len(), 2);

        let first = &items[0];
        assert_eq!(first.repo_id, "Wan-AI/Wan2.2-TI2V-5B");
        assert_eq!(first.task.as_deref(), Some("text-to-video"));
        assert_eq!(first.downloads, Some(20553));
        assert_eq!(first.license.as_deref(), Some("apache-2.0"));
        assert!(!first.gated);

        // gated 可能是字符串（manual），必须视为需要同意条款
        assert!(items[1].gated);
    }

    #[test]
    fn detail_parses_files_and_total() {
        let value: Value = serde_json::from_str(DETAIL_BODY).unwrap();
        let detail = parse_detail(&value, "Wan-AI/Wan2.2-T2V-A14B").unwrap();

        assert_eq!(detail.files.len(), 2);
        assert_eq!(detail.files[1].path, "Wan2.1_VAE.pth");
        assert!(detail.files[1].is_lfs);
        assert_eq!(detail.files[1].size_bytes, Some(507_609_880));
        assert_eq!(detail.total_size_bytes, Some(1807 + 507_609_880));
        assert_eq!(detail.license.as_deref(), Some("apache-2.0"));
    }

    #[test]
    fn detail_without_any_size_does_not_report_total() {
        let value: Value = serde_json::from_str(
            r#"{"id":"a/b","siblings":[{"rfilename":"x.bin"},{"rfilename":"y.bin"}]}"#,
        )
        .unwrap();
        let detail = parse_detail(&value, "a/b").unwrap();
        assert!(detail.total_size_bytes.is_none(), "缺体积时不得估算");
    }

    #[test]
    fn resolve_url_uses_resolve_main() {
        assert_eq!(
            resolve_url("https://hf-mirror.com/", "a/b", "weights/x.bin"),
            "https://hf-mirror.com/a/b/resolve/main/weights/x.bin"
        );
    }
}
