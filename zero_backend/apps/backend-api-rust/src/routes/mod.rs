pub mod admin;
pub mod ai;
pub mod conversations;
pub mod customers;
pub mod health;
pub mod messages;
pub mod options;
pub mod products;
pub mod realtime;
pub mod shopify;
pub mod widget;

pub fn routes() -> Vec<rocket::Route> {
    routes![
        admin::root_embedded_app,
        admin::app_home,
        admin::app_chat_dashboard,
        admin::app_product_sync,
        admin::app_customer_sync,
        admin::dashboard,
        admin::chat_dashboard,
        admin::product_sync_dashboard,
        admin::customer_sync_dashboard,
        admin::exchange_session,
        conversations::create,
        conversations::list,
        conversations::get,
        conversations::patch,
        conversations::assign,
        conversations::set_status,
        conversations::close,
        conversations::reopen,
        ai::suggestions,
        ai::widget_session_recommendations,
        ai::semantic_search,
        ai::intent,
        ai::reindex_product,
        messages::list,
        messages::create,
        messages::create_text,
        messages::mark_read,
        messages::typing,
        messages::product_push,
        messages::attachment,
        customers::list,
        customers::search,
        customers::get,
        customers::lookup,
        customers::sync,
        customers::sync_full,
        customers::sync_single,
        products::list,
        products::search,
        products::search_body,
        products::get,
        products::sync_full,
        products::sync_single,
        products::reindex,
        realtime::session,
        options::preflight,
        health::live,
        health::ready,
        shopify::install,
        shopify::callback,
        shopify::theme_editor_app_embed,
        shopify::receive_webhook_root,
        shopify::receive_webhook,
        widget::root,
        widget::chat,
        widget::stream,
        widget::collect_storefront_events
    ]
}
