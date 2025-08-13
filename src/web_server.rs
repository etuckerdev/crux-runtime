use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::convert::Infallible;
use std::sync::Arc;
use tokio::sync::Mutex;
use warp::Filter;

use crate::interactive_chat::{InteractiveChatInterface, ChatMessage};

/// Request body for chat API
#[derive(Debug, Deserialize)]
pub struct ChatRequest {
    pub message: String,
    pub manifold: Option<String>, // "auto" or specific manifold name
}

/// Response body for chat API
#[derive(Debug, Serialize)]
pub struct ChatResponse {
    pub response: String,
    pub manifold_used: String,
    pub reasoning_trace: String,
    pub timestamp: String,
}

/// Manifold information for UI
#[derive(Debug, Serialize)]
pub struct ManifoldInfo {
    pub name: String,
    pub emoji: String,
    pub description: String,
}

/// Chat history response
#[derive(Debug, Serialize)]
pub struct HistoryResponse {
    pub messages: Vec<ChatMessage>,
}

/// Status response
#[derive(Debug, Serialize)]
pub struct StatusResponse {
    pub status: String,
    pub version: String,
}

/// Success response
#[derive(Debug, Serialize)]
pub struct SuccessResponse {
    pub success: bool,
}

/// Manifolds list response
#[derive(Debug, Serialize)]
pub struct ManifoldsResponse {
    pub manifolds: Vec<ManifoldInfo>,
}

/// Shared state for the web server
pub struct WebServerState {
    pub chat_interface: Arc<Mutex<InteractiveChatInterface>>,
}

impl WebServerState {
    pub async fn new() -> Result<Self> {
        Ok(Self {
            chat_interface: Arc::new(Mutex::new(InteractiveChatInterface::new().await?)),
        })
    }
}

/// Start the CRUX web server
pub async fn start_web_server(port: u16) -> Result<()> {
    let state = Arc::new(WebServerState::new().await?);

    // CORS configuration
    let cors = warp::cors()
        .allow_any_origin()
        .allow_headers(vec!["content-type"])
        .allow_methods(vec!["GET", "POST", "OPTIONS"]);

    // Static files route
    let static_files = warp::path("static")
        .and(warp::fs::dir("./crux-runtime/src/web"));

    // Root route serves the main page
    let root = warp::path::end()
        .and(warp::fs::file("./crux-runtime/src/web/index.html"));

    // API routes
    let api = warp::path("api");

    // POST /api/chat
    let chat_state = state.clone();
    let chat_route = api
        .and(warp::path("chat"))
        .and(warp::path::end())
        .and(warp::post())
        .and(warp::body::json())
        .and_then(move |req: ChatRequest| {
            let state = chat_state.clone();
            async move { handle_chat(state, req).await }
        });

    // GET /api/history
    let history_state = state.clone();
    let history_route = api
        .and(warp::path("history"))
        .and(warp::path::end())
        .and(warp::get())
        .and_then(move || {
            let state = history_state.clone();
            async move { handle_history(state).await }
        });

    // POST /api/clear
    let clear_state = state.clone();
    let clear_route = api
        .and(warp::path("clear"))
        .and(warp::path::end())
        .and(warp::post())
        .and_then(move || {
            let state = clear_state.clone();
            async move { handle_clear(state).await }
        });

    // GET /api/manifolds
    let manifolds_route = api
        .and(warp::path("manifolds"))
        .and(warp::path::end())
        .and(warp::get())
        .and_then(handle_manifolds);

    // GET /api/status
    let status_route = api
        .and(warp::path("status"))
        .and(warp::path::end())
        .and(warp::get())
        .and_then(handle_status);

    // Combine all routes
    let routes = root
        .or(static_files)
        .or(chat_route)
        .or(history_route)
        .or(clear_route)
        .or(manifolds_route)
        .or(status_route)
        .with(cors);

    println!("🌐 CRUX Web Interface starting on http://localhost:{}", port);
    println!("📖 Open your browser to start chatting with CRUX!");

    warp::serve(routes)
        .run(([127, 0, 0, 1], port))
        .await;

    Ok(())
}

/// Handle chat messages
async fn handle_chat(
    state: Arc<WebServerState>, 
    req: ChatRequest
) -> Result<impl warp::Reply, Infallible> {
    let mut chat_interface = state.chat_interface.lock().await;
    
    // Process the message
    match process_chat_message(&mut chat_interface, &req.message, req.manifold.as_deref()).await {
        Ok(response) => Ok(warp::reply::json(&response)),
        Err(e) => {
            eprintln!("Error processing chat: {}", e);
            let error_response = ChatResponse {
                response: "Sorry, I encountered an error processing your message.".to_string(),
                manifold_used: "Error".to_string(),
                reasoning_trace: format!("Error: {}", e),
                timestamp: chrono::Utc::now().to_rfc3339(),
            };
            Ok(warp::reply::json(&error_response))
        }
    }
}

/// Process a chat message using the InteractiveChatInterface logic
async fn process_chat_message(
    chat_interface: &mut InteractiveChatInterface,
    message: &str,
    preferred_manifold: Option<&str>,
) -> Result<ChatResponse> {
    // Select manifold (use preferred if specified, otherwise auto-select)
    let selected_manifold = if let Some(manifold) = preferred_manifold {
        if manifold == "auto" {
            chat_interface.select_optimal_manifold(message)
        } else {
            manifold.to_string()
        }
    } else {
        chat_interface.select_optimal_manifold(message)
    };

    // Generate response
    let (response, reasoning_trace) = chat_interface
        .generate_natural_response(message, &selected_manifold)
        .await?;

    // Add to history
    let user_message = crate::interactive_chat::ChatMessage {
        role: "user".to_string(),
        content: message.to_string(),
        manifold_used: None,
        reasoning_trace: None,
    };
    
    let assistant_message = crate::interactive_chat::ChatMessage {
        role: "assistant".to_string(),
        content: response.clone(),
        manifold_used: Some(selected_manifold.clone()),
        reasoning_trace: Some(reasoning_trace.clone()),
    };

    chat_interface.conversation_history.push(user_message);
    chat_interface.conversation_history.push(assistant_message);

    Ok(ChatResponse {
        response,
        manifold_used: selected_manifold,
        reasoning_trace,
        timestamp: chrono::Utc::now().to_rfc3339(),
    })
}

/// Handle conversation history request
async fn handle_history(state: Arc<WebServerState>) -> Result<impl warp::Reply, Infallible> {
    let chat_interface = state.chat_interface.lock().await;
    let response = HistoryResponse {
        messages: chat_interface.conversation_history.clone(),
    };
    Ok(warp::reply::json(&response))
}

/// Handle clear conversation request
async fn handle_clear(state: Arc<WebServerState>) -> Result<impl warp::Reply, Infallible> {
    let mut chat_interface = state.chat_interface.lock().await;
    chat_interface.conversation_history.clear();
    let response = SuccessResponse { success: true };
    Ok(warp::reply::json(&response))
}

/// Handle manifolds list request
async fn handle_manifolds() -> Result<impl warp::Reply, Infallible> {
    let manifolds = vec![
        ManifoldInfo {
            name: "auto".to_string(),
            emoji: "🎯".to_string(),
            description: "Automatically select the best manifold for the query".to_string(),
        },
        ManifoldInfo {
            name: "Torus".to_string(),
            emoji: "🍩".to_string(),
            description: "Pattern recognition and optimization focus".to_string(),
        },
        ManifoldInfo {
            name: "Klein".to_string(),
            emoji: "🔄".to_string(),
            description: "Paradox resolution and complex problem solving".to_string(),
        },
        ManifoldInfo {
            name: "Mobius".to_string(),
            emoji: "🌀".to_string(),
            description: "Creative perspective transformation".to_string(),
        },
        ManifoldInfo {
            name: "Hyperbolic".to_string(),
            emoji: "📈".to_string(),
            description: "Innovative and exploratory thinking".to_string(),
        },
        ManifoldInfo {
            name: "Sphere".to_string(),
            emoji: "🌍".to_string(),
            description: "Balanced and comprehensive analysis".to_string(),
        },
    ];

    let response = ManifoldsResponse { manifolds };
    Ok(warp::reply::json(&response))
}

/// Handle status request
async fn handle_status() -> Result<impl warp::Reply, Infallible> {
    let response = StatusResponse {
        status: "ready".to_string(),
        version: "1.0.0".to_string(),
    };
    Ok(warp::reply::json(&response))
}
