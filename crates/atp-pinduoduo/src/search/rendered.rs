//! First page embedded by `search_result.html`: the same goods shown before
//! the page requests more. Never treat a login wall or a risk page as zero hits.

use atp_core::{Error, ErrorCode, Page, Post, Result, Value, ValueExt};

use crate::parse;

pub(super) fn first(store: &Value) -> Result<Option<Page<Post>>> {
  let data = store.at("data");
  if data.bool("hasLogin") == Some(false) {
    return Err(Error::auth(
      "the Pinduoduo search page did not accept the login",
    ));
  }
  let state = data.at("ssrListData");
  if state.bool("isRisk") == Some(true) || state.bool("isBlack") == Some(true) {
    return Err(
      Error::new(
        ErrorCode::PermissionDenied,
        "Pinduoduo restricted this search",
      )
      .with_hint(crate::ddk::LOGIN_HINT),
    );
  }
  if state.bool("hasError") == Some(true) {
    return Err(Error::upstream(
      "the Pinduoduo search page reported an error",
    ));
  }
  if state.bool("isNoResultList") == Some(true) {
    return Ok(Some(Page::last(vec![])));
  }
  let Some(list) = state.get("list").and_then(Value::as_array) else {
    return Ok(None); // A client-rendered page: load its first JSON page.
  };
  if list.is_empty() && state.bool("lastPage") != Some(true) {
    return Ok(None);
  }
  let items: Vec<_> = list.iter().filter_map(parse::goods).collect();
  if items.is_empty() && !list.is_empty() {
    return Err(Error::upstream("no recognizable goods in the search page"));
  }
  let next = if !items.is_empty() && state.bool("lastPage") != Some(true) {
    data
      .str("listID")
      .zip(state.str("flip"))
      .map(|(list, flip)| format!("2:{list}:{flip}"))
  } else {
    None
  };
  Ok(Some(Page::new(items, next)))
}

#[cfg(test)]
mod tests {
  use super::*;
  use atp_core::json;

  #[test]
  fn reads_visible_price_and_continues_the_same_list() {
    let s = json!({"data":{"hasLogin":true,"listID":"abc","ssrListData":{
      "page":1,"lastPage":false,"flip":"next","list":[{"goodsID":12345,"goodsName":"sample","price":2490,"priceInfo":"17.93","imgUrl":"//example.org/p.png"}]
    }}});
    let page = first(&s).unwrap().unwrap();
    assert_eq!(page.next_cursor.as_deref(), Some("2:abc:next"));
    let post = &page.items[0];
    assert_eq!(post.id, "12345");
    assert_eq!(post.title.as_deref(), Some("sample"));
    assert_eq!(post.price.as_ref().unwrap().amount, 17.93);
    assert_eq!(post.media.len(), 1);
  }

  #[test]
  fn distinguishes_no_hits_from_client_render_and_refusals() {
    assert!(first(&json!({"data":{}})).unwrap().is_none());
    let no_hits = json!({"data":{"ssrListData":{"isNoResultList":true}}});
    assert!(first(&no_hits).unwrap().unwrap().items.is_empty());
    assert_eq!(
      first(&json!({"data":{"hasLogin":false}})).unwrap_err().code,
      ErrorCode::NotAuthenticated
    );
    assert_eq!(
      first(&json!({"data":{"ssrListData":{"isRisk":true}}}))
        .unwrap_err()
        .code,
      ErrorCode::PermissionDenied
    );
  }
}
