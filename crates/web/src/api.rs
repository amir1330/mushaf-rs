use serde::de::DeserializeOwned;

pub async fn get_json<T: DeserializeOwned>(path: &str) -> Option<T> {
    let resp = gloo_net::http::Request::get(path).send().await.ok()?;
    if !resp.ok() {
        return None;
    }
    resp.json::<T>().await.ok()
}
