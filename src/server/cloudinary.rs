//! Signed image uploads to Cloudinary. Every stored image must be one of our Cloudinary uploads
//! or a site path ("/placeholder.svg"), as in the original.

use sha1::{Digest, Sha1};

fn env(key: &str) -> Option<String> {
    std::env::var(key).ok().filter(|v| !v.is_empty())
}

pub fn cloud_name() -> String {
    env("CLOUDINARY_CLOUD_NAME").unwrap_or_default()
}

pub fn is_allowed_image_url(url: &str) -> bool {
    let site_path = url.starts_with('/') && !url.starts_with("//") && !url.split('/').any(|s| s == "..");
    let cloud = cloud_name();
    let cloudinary = !cloud.is_empty() && url.starts_with(&format!("https://res.cloudinary.com/{cloud}/image/upload/"));
    site_path || cloudinary
}

pub fn signature(params: &str, secret: &str) -> String {
    hex::encode(Sha1::digest(format!("{params}{secret}").as_bytes()))
}

pub async fn upload(bytes: Vec<u8>, file_name: String, mime: String, folder: &str) -> Result<String, String> {
    let (Some(cloud), Some(key), Some(secret)) = (env("CLOUDINARY_CLOUD_NAME"), env("CLOUDINARY_API_KEY"), env("CLOUDINARY_API_SECRET")) else {
        return Err("Image uploads are not configured: set CLOUDINARY_CLOUD_NAME, CLOUDINARY_API_KEY, CLOUDINARY_API_SECRET".into());
    };
    let ts = chrono::Utc::now().timestamp().to_string();
    let sig = signature(&format!("folder={folder}&timestamp={ts}"), &secret);
    let part = reqwest::multipart::Part::bytes(bytes).file_name(file_name).mime_str(&mime).map_err(|e| e.to_string())?;
    let form = reqwest::multipart::Form::new()
        .part("file", part)
        .text("api_key", key)
        .text("timestamp", ts)
        .text("folder", folder.to_string())
        .text("signature", sig);
    let res: serde_json::Value = reqwest::Client::new()
        .post(format!("https://api.cloudinary.com/v1_1/{cloud}/image/upload"))
        .multipart(form)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;
    res["secure_url"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| res["error"]["message"].as_str().unwrap_or("Upload failed").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn signs_like_cloudinary_docs() {
        // Example from Cloudinary's "Generating authentication signatures" docs.
        assert_eq!(
            signature("eager=w_400,h_300,c_pad|w_260,h_200,c_crop&public_id=sample_image&timestamp=1315060510", "abcd"),
            "bfd09f95f331f558cbd1320e67aa8d488770583e"
        );
        assert!(is_allowed_image_url("/logo.svg"));
        assert!(!is_allowed_image_url("//evil.com/x.png"));
        assert!(!is_allowed_image_url("https://evil.com/x.png"));
    }
}
