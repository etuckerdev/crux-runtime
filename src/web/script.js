// CRUX Web Interface JavaScript
class CruxChat {
    constructor() {
        this.apiBase = '/api';
        this.debugMode = false;
        this.isConnected = true;
        this.currentManifold = 'auto';
        
        this.initializeElements();
        this.bindEvents();
        this.loadManifolds();
        this.checkConnection();
        
        // Auto-resize textarea
        this.setupTextareaAutoResize();
    }

    initializeElements() {
        // Core elements
        this.chatMessages = document.getElementById('chat-messages');
        this.messageInput = document.getElementById('message-input');
        this.sendButton = document.getElementById('send-button');
        this.typingIndicator = document.getElementById('typing-indicator');
        
        // Control elements
        this.manifoldSelect = document.getElementById('manifold-select');
        this.debugToggle = document.getElementById('debug-toggle');
        this.clearChat = document.getElementById('clear-chat');
        this.connectionStatus = document.getElementById('connection-status');
        this.manifoldStatus = document.getElementById('manifold-status');
        
        // Input footer elements
        this.charCount = document.querySelector('.char-count');
    }

    bindEvents() {
        // Send message events
        this.sendButton.addEventListener('click', () => this.sendMessage());
        this.messageInput.addEventListener('keydown', (e) => {
            if (e.key === 'Enter' && !e.shiftKey) {
                e.preventDefault();
                this.sendMessage();
            }
        });

        // Input events
        this.messageInput.addEventListener('input', () => this.updateInputState());
        this.messageInput.addEventListener('paste', () => {
            setTimeout(() => this.updateInputState(), 10);
        });

        // Control events
        this.manifoldSelect.addEventListener('change', () => this.updateManifoldSelection());
        this.debugToggle.addEventListener('click', () => this.toggleDebugMode());
        this.clearChat.addEventListener('click', () => this.clearConversation());

        // Connection monitoring
        window.addEventListener('online', () => this.updateConnectionStatus(true));
        window.addEventListener('offline', () => this.updateConnectionStatus(false));
    }

    setupTextareaAutoResize() {
        this.messageInput.addEventListener('input', () => {
            this.messageInput.style.height = 'auto';
            this.messageInput.style.height = Math.min(this.messageInput.scrollHeight, 120) + 'px';
        });
    }

    async loadManifolds() {
        try {
            const response = await fetch(`${this.apiBase}/manifolds`);
            const data = await response.json();
            
            // Clear existing options except auto
            const autoOption = this.manifoldSelect.querySelector('option[value="auto"]');
            this.manifoldSelect.innerHTML = '';
            this.manifoldSelect.appendChild(autoOption);
            
            // Add manifold options
            data.manifolds.forEach(manifold => {
                if (manifold.name !== 'auto') {
                    const option = document.createElement('option');
                    option.value = manifold.name;
                    option.textContent = `${manifold.emoji} ${manifold.description}`;
                    this.manifoldSelect.appendChild(option);
                }
            });
        } catch (error) {
            console.error('Failed to load manifolds:', error);
        }
    }

    updateInputState() {
        const value = this.messageInput.value.trim();
        const length = this.messageInput.value.length;
        
        // Update character count
        this.charCount.textContent = `${length} / 4000`;
        
        // Update send button state
        this.sendButton.disabled = !value || length > 4000;
        
        // Update manifold status
        if (value) {
            const predictedManifold = this.predictManifold(value);
            this.manifoldStatus.textContent = `Will use: ${this.getManifoldEmoji(predictedManifold)} ${predictedManifold}`;
        } else {
            this.manifoldStatus.textContent = 'Auto-selecting manifold';
        }
    }

    predictManifold(input) {
        if (this.currentManifold !== 'auto') {
            return this.currentManifold;
        }

        const text = input.toLowerCase();
        
        if (text.includes('paradox') || text.includes('contradiction') || 
            text.includes('impossible') || text.includes('conflict')) {
            return 'Klein';
        }
        
        if (text.includes('transform') || text.includes('perspective') || 
            text.includes('flip') || text.includes('dual')) {
            return 'Mobius';
        }
        
        if (text.includes('creative') || text.includes('brainstorm') || 
            text.includes('explore') || text.includes('innovate')) {
            return 'Hyperbolic';
        }
        
        if (text.includes('repeat') || text.includes('cycle') || 
            text.includes('pattern') || text.includes('optimize')) {
            return 'Torus';
        }
        
        if (text.includes('global') || text.includes('overall') || 
            text.includes('balanced') || text.includes('comprehensive')) {
            return 'Sphere';
        }
        
        return 'Sphere';
    }

    getManifoldEmoji(manifold) {
        const emojis = {
            'Torus': '🍩',
            'Klein': '🔄',
            'Mobius': '🌀',
            'Hyperbolic': '📈',
            'Sphere': '🌍',
            'auto': '🎯'
        };
        return emojis[manifold] || '🧠';
    }

    updateManifoldSelection() {
        this.currentManifold = this.manifoldSelect.value;
        this.updateInputState();
    }

    toggleDebugMode() {
        this.debugMode = !this.debugMode;
        this.debugToggle.classList.toggle('active', this.debugMode);
        
        // Update existing messages
        const debugInfoElements = document.querySelectorAll('.debug-info');
        debugInfoElements.forEach(el => {
            el.style.display = this.debugMode ? 'block' : 'none';
        });
    }

    async sendMessage() {
        const message = this.messageInput.value.trim();
        if (!message || this.sendButton.disabled) return;

        // Clear input and disable send button
        this.messageInput.value = '';
        this.updateInputState();
        this.messageInput.style.height = 'auto';

        // Remove welcome message if present
        const welcomeMessage = document.querySelector('.welcome-message');
        if (welcomeMessage) {
            welcomeMessage.remove();
        }

        // Add user message
        this.addMessage('user', message);

        // Show typing indicator
        this.showTypingIndicator();

        try {
            const response = await fetch(`${this.apiBase}/chat`, {
                method: 'POST',
                headers: {
                    'Content-Type': 'application/json'
                },
                body: JSON.stringify({
                    message: message,
                    manifold: this.currentManifold
                })
            });

            const data = await response.json();
            
            // Hide typing indicator
            this.hideTypingIndicator();

            // Add assistant response
            this.addMessage('assistant', data.response, {
                manifold: data.manifold_used,
                reasoning: data.reasoning_trace,
                timestamp: data.timestamp
            });

        } catch (error) {
            console.error('Error sending message:', error);
            this.hideTypingIndicator();
            this.addMessage('assistant', 'Sorry, I encountered an error. Please try again.', {
                manifold: 'Error',
                reasoning: `Connection error: ${error.message}`,
                timestamp: new Date().toISOString()
            });
            this.updateConnectionStatus(false);
        }
    }

    addMessage(role, content, meta = {}) {
        const messageDiv = document.createElement('div');
        messageDiv.className = `message ${role}`;

        const avatar = document.createElement('div');
        avatar.className = 'avatar';
        avatar.textContent = role === 'user' ? '👤' : '🤖';

        const messageContent = document.createElement('div');
        messageContent.className = 'message-content';

        const messageBubble = document.createElement('div');
        messageBubble.className = 'message-bubble';
        messageBubble.textContent = content;

        messageContent.appendChild(messageBubble);

        // Add metadata for assistant messages
        if (role === 'assistant' && meta.manifold) {
            const messageMetaDiv = document.createElement('div');
            messageMetaDiv.className = 'message-meta';

            const manifoldBadge = document.createElement('div');
            manifoldBadge.className = 'manifold-badge';
            manifoldBadge.innerHTML = `${this.getManifoldEmoji(meta.manifold)} ${meta.manifold}`;

            const timestamp = document.createElement('span');
            timestamp.textContent = this.formatTime(meta.timestamp);

            messageMetaDiv.appendChild(manifoldBadge);
            messageMetaDiv.appendChild(timestamp);
            messageContent.appendChild(messageMetaDiv);

            // Add debug info if enabled
            if (this.debugMode && meta.reasoning) {
                const debugInfo = document.createElement('div');
                debugInfo.className = 'debug-info';
                debugInfo.innerHTML = `
                    <div class="debug-label">🔧 Reasoning Trace:</div>
                    <div class="debug-content">${meta.reasoning}</div>
                `;
                messageContent.appendChild(debugInfo);
            }
        }

        messageDiv.appendChild(avatar);
        messageDiv.appendChild(messageContent);

        this.chatMessages.appendChild(messageDiv);
        this.scrollToBottom();
    }

    showTypingIndicator() {
        this.typingIndicator.style.display = 'flex';
        this.scrollToBottom();
    }

    hideTypingIndicator() {
        this.typingIndicator.style.display = 'none';
    }

    scrollToBottom() {
        this.chatMessages.parentElement.scrollTop = this.chatMessages.parentElement.scrollHeight;
    }

    formatTime(timestamp) {
        const date = new Date(timestamp);
        return date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' });
    }

    async clearConversation() {
        if (!confirm('Clear conversation history?')) return;

        try {
            await fetch(`${this.apiBase}/clear`, { method: 'POST' });
            
            // Clear UI
            this.chatMessages.innerHTML = `
                <div class="welcome-message">
                    <div class="welcome-icon">🌟</div>
                    <h2>Welcome to CRUX AI Assistant!</h2>
                    <p>I'm powered by advanced geometric manifold reasoning to provide enhanced insights and solutions.</p>
                    <div class="manifold-preview">
                        <div class="manifold-item">🍩 <span>Pattern Analysis</span></div>
                        <div class="manifold-item">🔄 <span>Paradox Resolution</span></div>
                        <div class="manifold-item">🌀 <span>Creative Transformation</span></div>
                        <div class="manifold-item">📈 <span>Innovative Thinking</span></div>
                        <div class="manifold-item">🌍 <span>Comprehensive Analysis</span></div>
                    </div>
                    <p class="welcome-cta">Ask me anything to get started!</p>
                </div>
            `;
            
        } catch (error) {
            console.error('Error clearing conversation:', error);
        }
    }

    async checkConnection() {
        try {
            const response = await fetch(`${this.apiBase}/status`);
            const data = await response.json();
            this.updateConnectionStatus(data.status === 'ready');
        } catch (error) {
            this.updateConnectionStatus(false);
        }
    }

    updateConnectionStatus(connected) {
        this.isConnected = connected;
        const statusEl = this.connectionStatus;
        const statusText = statusEl.querySelector('.status-text');
        
        statusEl.className = 'connection-status';
        if (connected) {
            statusEl.classList.add('connected');
            statusText.textContent = 'Connected';
        } else {
            statusEl.classList.add('disconnected');
            statusText.textContent = 'Disconnected';
        }
    }
}

// Initialize the chat when DOM is loaded
document.addEventListener('DOMContentLoaded', () => {
    window.cruxChat = new CruxChat();
});

// Export for debugging
window.CruxChat = CruxChat;
