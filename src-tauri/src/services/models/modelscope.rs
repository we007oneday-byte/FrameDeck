//! 魔搭（ModelScope）公开接口。
//!
//! 实测（2026-12）以下三个接口可用：
//! - `GET /openapi/v1/models?PageSize=&PageNumber=`：官方模型列表。
//!   服务端忽略分页与关键词参数（`PageSize/PageNumber/Name/Search` 实测均返回同一批 10 条），
//!   因此这里只把它当作「官方精选/趋势列表」，并在返回值里明确标注，不假装是关键词检索。
//! - `GET /openapi/v1/models/{namespace}/{name}`：模型详情。
//! - `GET /api/v1/models/{namespace}/{name}/repo/files?Revision=master&Recursive=true`：文件清单。
//! - 下载：`GET /api/v1/models/{namespace}/{name}/repo?Revision=master&FilePath={path}`。

use serde_json::Value;

use crate::domain::model::{ModelDetail, ModelFile, ModelSummary, ModelSource};
use crate::errors::{AppError, ErrorAction, ErrorCode};

use super::http;
use super::paths;

pub const ENDPOINT: &str = "https://modelscope.cn";

pub const LIST_NOTE: &str = "魔搭公开接口不提供关键词检索，这里展示的是官方模型列表；已知仓库可直接输入「命名空间/模型名」查看详情。";

pub fn featured(
    client: &http::CurlClient,
    token: Option<&str>,
    limit: usize,
) -> Result<Vec<ModelSummary>, AppError> {
    let url = format!("{ENDPOINT}/openapi/v1/models?PageSize={limit}&PageNumber=1");
    let value = client.get_json(&url, token, "魔搭模型列表")?;
    Ok(parse_list(&value))
}

pub fn detail(
    client: &http::CurlClient,
    token: Option<&str>,
    repo: &str,
) -> Result<ModelDetail, AppError> {
    let (namespace, name) = paths::split_repo(repo)?;
    let url = format!("{ENDPOINT}/openapi/v1/models/{namespace}/{name}");
    let value = client.get_json(&url, token, "魔搭模型详情")?;
    parse_detail(&value, repo)
}

pub fn files(
    client: &http::CurlClient,
    token: Option<&str>,
    repo: &str,
) -> Result<Vec<ModelFile>, AppError> {
    let (namespace, name) = paths::split_repo(repo)?;
    let url = format!(
        "{ENDPOINT}/api/v1/models/{namespace}/{name}/repo/files?Revision=master&Recursive=true"
    );
    let value = client.get_json(&url, token, "魔搭模型文件清单")?;
    Ok(parse_files(&value))
}

/// 下载直链（服务端 302 到 CDN，curl 会跟随重定向）。
pub fn download_url(repo: &str, path: &str) -> Result<String, AppError> {
    let (namespace, name) = paths::split_repo(repo)?;
    Ok(format!(
        "{ENDPOINT}/api/v1/models/{namespace}/{name}/repo?Revision=master&FilePath={}",
        http::encode_query(path)
    ))
}

pub fn web_url(repo: &str) -> String {
    format!("{ENDPOINT}/models/{repo}")
}

pub fn parse_list(value: &Value) -> Vec<ModelSummary> {
    let Some(items) = value
        .get("data")
        .and_then(|data| data.get("models"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };

    items
        .iter()
        .filter_map(|item| {
            let repo_id = item.get("id")?.as_str()?.to_string();
            let tags = string_list(item.get("tags"));
            Some(ModelSummary {
                source: ModelSource::ModelScope,
                display_name: item
                    .get("display_name")
                    .and_then(Value::as_str)
                    .filter(|name| !name.is_empty())
                    .unwrap_or(&repo_id)
                    .to_string(),
                repo_id,
                task: first_string(item.get("tasks")),
                downloads: item.get("downloads").and_then(Value::as_u64),
                likes: item.get("likes").and_then(Value::as_u64),
                license: item
                    .get("license")
                    .and_then(Value::as_str)
                    .filter(|value| !value.is_empty())
                    .map(str::to_string),
                tags,
                updated_at: item
                    .get("last_modified")
                    .and_then(Value::as_str)
                    .map(str::to_string),
                gated: item.get("gated").and_then(Value::as_bool).unwrap_or(false),
                private: item
                    .get("private")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
            })
        })
        .collect()
}

pub fn parse_detail(value: &Value, requested_repo: &str) -> Result<ModelDetail, AppError> {
    let data = value.get("data").ok_or_else(|| {
        AppError::new(
            ErrorCode::ModelMissing,
            format!("魔搭未返回该模型的详情：{requested_repo}。请确认仓库标识是否存在。"),
        )
        .with_action(ErrorAction::Retry)
    })?;

    let repo_id = data
        .get("id")
        .and_then(Value::as_str)
        .unwrap_or(requested_repo)
        .to_string();
    let tags = string_list(data.get("tags"));

    Ok(ModelDetail {
        source: ModelSource::ModelScope,
        display_name: data
            .get("display_name")
            .and_then(Value::as_str)
            .filter(|name| !name.is_empty())
            .unwrap_or(&repo_id)
            .to_string(),
        repo_id: repo_id.clone(),
        // readme 是整篇 Markdown，不塞进 IPC 载荷；描述为空串时视为没有
        description: data
            .get("description")
            .and_then(Value::as_str)
            .filter(|text| !text.trim().is_empty())
            .map(|text| text.trim().to_string()),
        task: first_string(data.get("tasks")),
        license: data
            .get("license")
            .and_then(Value::as_str)
            .filter(|value| !value.is_empty())
            .map(str::to_string),
        tags,
        downloads: data.get("downloads").and_then(Value::as_u64),
        likes: data.get("likes").and_then(Value::as_u64),
        updated_at: data
            .get("last_modified")
            .and_then(Value::as_str)
            .map(str::to_string),
        // 站点给出的是整个仓库体积（含未下载文件），文件清单另行提供精确值
        total_size_bytes: data.get("file_size").and_then(Value::as_u64),
        files: Vec::new(),
        web_url: web_url(&repo_id),
        local_dir: None,
        local_size_bytes: None,
    })
}

pub fn parse_files(value: &Value) -> Vec<ModelFile> {
    let Some(items) = value
        .get("Data")
        .and_then(|data| data.get("Files"))
        .and_then(Value::as_array)
    else {
        return Vec::new();
    };

    items
        .iter()
        .filter_map(|item| {
            let kind = item.get("Type").and_then(Value::as_str).unwrap_or("blob");
            if kind != "blob" {
                return None;
            }
            let path = item
                .get("Path")
                .and_then(Value::as_str)
                .or_else(|| item.get("Name").and_then(Value::as_str))?
                .to_string();
            Some(ModelFile {
                path,
                size_bytes: item.get("Size").and_then(Value::as_u64),
                is_lfs: item.get("IsLFS").and_then(Value::as_bool).unwrap_or(false),
            })
        })
        .collect()
}

pub fn total_size(files: &[ModelFile]) -> Option<u64> {
    if files.is_empty() || files.iter().any(|file| file.size_bytes.is_none()) {
        return None;
    }
    Some(files.iter().filter_map(|file| file.size_bytes).sum())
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

fn first_string(value: Option<&Value>) -> Option<String> {
    value
        .and_then(Value::as_array)
        .and_then(|items| items.first())
        .and_then(Value::as_str)
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST_BODY: &str = r#"{"success":true,"data":{"models":[
        {"id":"Wan-AI/Wan2.2-T2V-A14B","display_name":"通义万相2.2-文生视频-A14B",
         "downloads":304438,"likes":230,"license":"apache-2.0","tasks":["text-to-video"],
         "file_size":126201626270,"last_modified":"2025-11-06T07:41:46Z","gated":false,
         "tags":["license:apache-2.0","custom_tag:wan"]},
        {"id":"nanbeige/Nanbeige4.3-3B","display_name":"","downloads":276,"likes":77,
         "license":"","tasks":[],"gated":true,"tags":[]}
    ]}}"#;

    const FILES_BODY: &str = r#"{"Code":200,"Data":{"Files":[
        {"Name":"assets","Path":"assets","Type":"tree","Size":0},
        {"Name":".gitattributes","Path":".gitattributes","Type":"blob","Size":2114,"IsLFS":false},
        {"Name":"Wan2.1_VAE.pth","Path":"Wan2.1_VAE.pth","Type":"blob","Size":507609880,"IsLFS":true}
    ]}}"#;

    #[test]
    fn list_parses_display_name_and_license() {
        let value: Value = serde_json::from_str(LIST_BODY).unwrap();
        let items = parse_list(&value);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].display_name, "通义万相2.2-文生视频-A14B");
        assert_eq!(items[0].task.as_deref(), Some("text-to-video"));
        assert_eq!(items[0].license.as_deref(), Some("apache-2.0"));
        // 空 license / 空展示名要有合理兜底
        assert_eq!(items[1].display_name, "nanbeige/Nanbeige4.3-3B");
        assert!(items[1].license.is_none());
        assert!(items[1].gated);
    }

    #[test]
    fn files_skip_trees_and_keep_sizes() {
        let value: Value = serde_json::from_str(FILES_BODY).unwrap();
        let files = parse_files(&value);
        assert_eq!(files.len(), 2);
        assert_eq!(files[1].path, "Wan2.1_VAE.pth");
        assert!(files[1].is_lfs);
        assert_eq!(total_size(&files), Some(2114 + 507_609_880));
    }

    #[test]
    fn download_url_encodes_file_path() {
        let url = download_url("Wan-AI/Wan2.2-T2V-A14B", "sub dir/a+b.bin").unwrap();
        assert!(url.contains("FilePath=sub%20dir/a%2Bb.bin"), "实际：{url}");
        assert!(url.starts_with("https://modelscope.cn/api/v1/models/Wan-AI/Wan2.2-T2V-A14B/repo"));
    }

    #[test]
    fn detail_without_data_is_model_missing() {
        let value: Value = serde_json::from_str(r#"{"success":false}"#).unwrap();
        let err = parse_detail(&value, "a/b").unwrap_err();
        assert_eq!(err.code, ErrorCode::ModelMissing);
    }
}
