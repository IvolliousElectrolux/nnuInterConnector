// ============================================
// NNU InterConnector - 前端逻辑
// ============================================

const { invoke } = window.__TAURI__.core;
const { listen } = window.__TAURI__.event;

// ============================================
// 状态管理
// ============================================

const state = {
    myId: null,
    myIp: null,
    connected: false,
    connectionMode: 'manual',
    connections: [],
    pendingRequest: null,
    connectingTo: null,
};

// ============================================
// DOM 元素
// ============================================

const elements = {
    myIp: document.getElementById('my-ip'),
    myId: document.getElementById('my-id'),
    ipDisplay: document.getElementById('ip-display'),
    idDisplay: document.getElementById('id-display'),
    connectionCount: document.getElementById('connection-count'),
    connectionList: document.getElementById('connection-list'),
    emptyState: document.getElementById('empty-state'),
    modeToggle: document.getElementById('mode-toggle'),
    
    // Buttons
    btnConnect: document.getElementById('btn-connect'),
    
    // Request Modal
    requestModal: document.getElementById('request-modal'),
    requestTimer: document.getElementById('request-timer'),
    requesterId: document.getElementById('requester-id'),
    requesterIp: document.getElementById('requester-ip'),
    btnAccept: document.getElementById('btn-accept'),
    btnReject: document.getElementById('btn-reject'),
    
    // Connect Modal
    connectModal: document.getElementById('connect-modal'),
    targetIdInput: document.getElementById('target-id-input'),
    inputHint: document.getElementById('input-hint'),
    btnStartConnect: document.getElementById('btn-start-connect'),
    btnCancelConnect: document.getElementById('btn-cancel-connect'),
    closeConnectModal: document.getElementById('close-connect-modal'),
    
    // Progress Modal
    progressModal: document.getElementById('progress-modal'),
    targetIdDisplay: document.getElementById('target-id-display'),
    progressFill: document.getElementById('progress-fill'),
    progressText: document.getElementById('progress-text'),
    btnCancelProgress: document.getElementById('btn-cancel-progress'),
    
    // Toast
    toastContainer: document.getElementById('toast-container'),
};

// ============================================
// 初始化
// ============================================

async function init() {
    console.log('Initializing NNU InterConnector...');
    
    // 绑定事件
    bindEvents();
    
    // 监听 Tauri 事件
    await setupEventListeners();
    
    // 获取校园网 IP
    try {
        const ip = await invoke('get_campus_ip');
        state.myIp = ip;
        elements.myIp.textContent = ip;
    } catch (error) {
        console.error('Failed to get campus IP:', error);
        elements.myIp.textContent = '非校园网';
    }
    
    // 连接服务器 (无论 IP 检测是否成功都尝试连接)
    try {
        // 从 config.js 读取服务器配置
        const serverIp = window.SERVER_CONFIG?.ip || '127.0.0.1';
        const serverPort = window.SERVER_CONFIG?.port || 8080;
        
        console.log(`Connecting to server: ${serverIp}:${serverPort}`);
        await invoke('connect_to_server', { serverIp, serverPort });
        console.log('Connected to server');
    } catch (error) {
        console.error('Failed to connect to server:', error);
        showToast('连接服务器失败: ' + error, 'error');
    }
}

// ============================================
// 事件绑定
// ============================================

function bindEvents() {
    // 复制 IP/ID
    elements.ipDisplay.addEventListener('click', () => {
        if (state.myIp) {
            copyToClipboard(state.myIp);
            showToast('IP 已复制');
        }
    });
    
    elements.idDisplay.addEventListener('click', () => {
        if (state.myId) {
            copyToClipboard(String(state.myId));
            showToast('ID 已复制');
        }
    });
    
    // 模式切换
    elements.modeToggle.querySelectorAll('.mode-btn').forEach(btn => {
        btn.addEventListener('click', () => {
            const mode = btn.dataset.mode;
            setConnectionMode(mode);
        });
    });
    
    // 发起连接
    elements.btnConnect.addEventListener('click', () => {
        showModal(elements.connectModal);
        elements.targetIdInput.focus();
    });
    
    // 连接对话框
    elements.closeConnectModal.addEventListener('click', () => hideModal(elements.connectModal));
    elements.btnCancelConnect.addEventListener('click', () => hideModal(elements.connectModal));
    
    elements.targetIdInput.addEventListener('input', (e) => {
        e.target.value = e.target.value.replace(/\D/g, '').slice(0, 6);
        validateTargetId();
    });
    
    elements.targetIdInput.addEventListener('keydown', (e) => {
        if (e.key === 'Enter' && validateTargetId()) {
            startConnection();
        }
    });
    
    elements.btnStartConnect.addEventListener('click', () => {
        if (validateTargetId()) {
            startConnection();
        }
    });
    
    // 进度对话框
    elements.btnCancelProgress.addEventListener('click', cancelConnection);
    
    // 请求对话框
    elements.btnAccept.addEventListener('click', acceptRequest);
    elements.btnReject.addEventListener('click', rejectRequest);
}

// ============================================
// Tauri 事件监听
// ============================================

async function setupEventListeners() {
    // 注册成功
    await listen('registration-success', (event) => {
        state.myId = event.payload;
        state.connected = true;
        elements.myId.textContent = event.payload;
        console.log('Registered with ID:', event.payload);
    });
    
    // 收到连接请求
    await listen('connection-request', (event) => {
        const { requesterId, requesterIp } = event.payload;
        console.log('Connection request from:', requesterId, requesterIp);
        
        if (state.connectionMode === 'auto_accept') {
            invoke('accept_connection', { requesterId });
            showToast(`已自动接受来自 ${requesterId} 的连接`);
        } else if (state.connectionMode === 'auto_reject') {
            invoke('reject_connection', { requesterId });
            showToast(`已自动拒绝来自 ${requesterId} 的连接`, 'warning');
        } else {
            showConnectionRequest(requesterId, requesterIp);
        }
    });
    
    // 连接建立
    await listen('connection-established', (event) => {
        const { peerId, peerIp } = event.payload;
        console.log('Connection established with:', peerId, peerIp);
        
        hideModal(elements.progressModal);
        
        addConnectionToList(peerId, peerIp, 'connecting');
        showToast(`已与 ${peerId} 建立连接`, 'success');
    });
    
    // 连接状态变化
    await listen('connection-status-changed', (event) => {
        const { peerId, status } = event.payload;
        updateConnectionStatus(peerId, status);
    });
    
    // 连接被拒绝
    await listen('connection-rejected', (event) => {
        const rejecterId = event.payload;
        console.log('Connection rejected by:', rejecterId);
        
        hideModal(elements.progressModal);
        showToast(`连接被 ${rejecterId} 拒绝`, 'warning');
    });
    
    // 连接失败
    await listen('connection-failed', (event) => {
        const errorCode = event.payload;
        console.log('Connection failed, code:', errorCode);
        
        hideModal(elements.progressModal);
        
        const messages = {
            1: '目标 ID 不存在',
            2: '目标不在线',
            3: '连接超时',
            4: '请等待当前请求完成',
            5: '已被对方永久拒绝',
            6: '请求过于频繁, 请稍后再试',
            7: '无效的 ID',
        };
        
        showToast(messages[errorCode] || '连接失败', 'error');
    });
    
    // 连接超时
    await listen('connection-timeout', (event) => {
        const requesterId = event.payload;
        console.log('Connection request timed out:', requesterId);
        
        hideModal(elements.requestModal);
        state.pendingRequest = null;
    });
    
    // 连接被取消
    await listen('connection-cancelled', (event) => {
        const otherId = event.payload;
        console.log('Connection cancelled:', otherId);
        
        hideModal(elements.requestModal);
        hideModal(elements.progressModal);
        state.pendingRequest = null;
        state.connectingTo = null;
    });
    
    // 对方断开连接
    await listen('peer-disconnected', (event) => {
        const { peerId, peerIp } = event.payload;
        console.log('Peer disconnected:', peerId, peerIp);
        
        removeConnectionFromList(peerId);
        showToast(`${peerId} 已断开连接`, 'warning');
    });
    
    // 服务器断开
    await listen('server-disconnected', () => {
        console.log('Server disconnected');
        state.connected = false;
        state.myId = null;
        elements.myId.textContent = '------';
        showToast('服务器连接已断开', 'error');
    });
}

// ============================================
// 连接管理
// ============================================

function validateTargetId() {
    const value = elements.targetIdInput.value;
    const hint = elements.inputHint;
    
    if (value.length === 0) {
        hint.textContent = '';
        return false;
    }
    
    if (value.length < 6) {
        hint.textContent = '请输入 6 位数字';
        return false;
    }
    
    const id = parseInt(value, 10);
    
    if (id < 100000 || id > 999999) {
        hint.textContent = 'ID 范围: 100000 - 999999';
        return false;
    }
    
    if (id === state.myId) {
        hint.textContent = '不能连接到自己';
        return false;
    }
    
    // 检查是否已连接
    if (state.connections.some(c => c.peerId === id)) {
        hint.textContent = '已建立连接';
        return false;
    }
    
    hint.textContent = '';
    return true;
}

async function startConnection() {
    const targetId = parseInt(elements.targetIdInput.value, 10);
    
    hideModal(elements.connectModal);
    showModal(elements.progressModal);
    
    elements.targetIdDisplay.textContent = targetId;
    elements.progressFill.style.width = '30%';
    elements.progressText.textContent = '发送请求中...';
    
    state.connectingTo = targetId;
    
    try {
        await invoke('request_connection', { targetId });
        elements.progressFill.style.width = '60%';
        elements.progressText.textContent = '等待对方响应...';
    } catch (error) {
        hideModal(elements.progressModal);
        showToast('发送连接请求失败', 'error');
    }
    
    // 重置输入
    elements.targetIdInput.value = '';
    elements.inputHint.textContent = '';
}

async function cancelConnection() {
    if (state.connectingTo) {
        try {
            await invoke('cancel_connection', { targetId: state.connectingTo });
        } catch (error) {
            console.error('Failed to cancel connection:', error);
        }
    }
    
    hideModal(elements.progressModal);
    state.connectingTo = null;
}

// ============================================
// 连接请求处理
// ============================================

let requestTimerInterval = null;
let requestTimeout = 30;

function showConnectionRequest(requesterId, requesterIp) {
    state.pendingRequest = { requesterId, requesterIp };
    
    elements.requesterId.textContent = requesterId;
    elements.requesterIp.textContent = requesterIp;
    
    requestTimeout = 30;
    elements.requestTimer.textContent = `${requestTimeout}s`;
    
    showModal(elements.requestModal);
    
    // 开始倒计时
    if (requestTimerInterval) {
        clearInterval(requestTimerInterval);
    }
    
    requestTimerInterval = setInterval(() => {
        requestTimeout--;
        elements.requestTimer.textContent = `${requestTimeout}s`;
        
        if (requestTimeout <= 0) {
            clearInterval(requestTimerInterval);
            hideModal(elements.requestModal);
            state.pendingRequest = null;
        }
    }, 1000);
}

async function acceptRequest() {
    if (!state.pendingRequest) return;
    
    clearInterval(requestTimerInterval);
    hideModal(elements.requestModal);
    
    try {
        await invoke('accept_connection', { requesterId: state.pendingRequest.requesterId });
    } catch (error) {
        showToast('接受连接失败', 'error');
    }
    
    state.pendingRequest = null;
}

async function rejectRequest() {
    if (!state.pendingRequest) return;
    
    clearInterval(requestTimerInterval);
    hideModal(elements.requestModal);
    
    try {
        await invoke('reject_connection', { requesterId: state.pendingRequest.requesterId });
    } catch (error) {
        console.error('Failed to reject connection:', error);
    }
    
    state.pendingRequest = null;
}

// ============================================
// 连接列表管理
// ============================================

function addConnectionToList(peerId, peerIp, status) {
    // 更新状态
    state.connections.push({ peerId, peerIp, status, time: new Date() });
    
    // 隐藏空状态
    elements.emptyState.classList.add('hidden');
    
    // 更新计数
    elements.connectionCount.textContent = state.connections.length;
    
    // 创建行元素
    const row = document.createElement('div');
    row.className = 'connection-row';
    row.dataset.peerId = peerId;
    
    row.innerHTML = `
        <div class="col">
            <span class="peer-id" data-copy="${peerId}">${peerId}</span>
        </div>
        <div class="col">
            <span class="peer-ip" data-copy="${peerIp}">${peerIp}</span>
        </div>
        <div class="col">
            <span class="status ${status}">
                <span class="status-dot"></span>
                ${getStatusText(status)}
            </span>
        </div>
        <div class="col">
            <span class="time">${formatTime(new Date())}</span>
        </div>
        <div class="col">
            <button class="btn btn-danger btn-sm btn-disconnect">断开</button>
        </div>
    `;
    
    // 绑定复制事件
    row.querySelectorAll('[data-copy]').forEach(el => {
        el.addEventListener('click', () => {
            copyToClipboard(el.dataset.copy);
            showToast('已复制');
        });
    });
    
    // 绑定断开事件
    row.querySelector('.btn-disconnect').addEventListener('click', () => {
        disconnectPeer(peerId);
    });
    
    elements.connectionList.insertBefore(row, elements.emptyState);
}

function updateConnectionStatus(peerId, status) {
    const row = elements.connectionList.querySelector(`[data-peer-id="${peerId}"]`);
    if (!row) return;
    
    const statusEl = row.querySelector('.status');
    statusEl.className = `status ${status}`;
    statusEl.innerHTML = `
        <span class="status-dot"></span>
        ${getStatusText(status)}
    `;
    
    // 更新状态数据
    const conn = state.connections.find(c => c.peerId === peerId);
    if (conn) {
        conn.status = status;
    }
}

function removeConnectionFromList(peerId) {
    const row = elements.connectionList.querySelector(`[data-peer-id="${peerId}"]`);
    if (row) {
        row.remove();
    }
    
    state.connections = state.connections.filter(c => c.peerId !== peerId);
    elements.connectionCount.textContent = state.connections.length;
    
    if (state.connections.length === 0) {
        elements.emptyState.classList.remove('hidden');
    }
}

async function disconnectPeer(peerId) {
    try {
        await invoke('disconnect_peer', { peerId });
        removeConnectionFromList(peerId);
        showToast(`已断开与 ${peerId} 的连接`);
    } catch (error) {
        showToast('断开连接失败', 'error');
    }
}

function getStatusText(status) {
    const texts = {
        connecting: '连接中',
        connected: '已连接',
        failed: '失败',
        disconnecting: '断开中',
    };
    return texts[status] || status;
}

function formatTime(date) {
    const h = String(date.getHours()).padStart(2, '0');
    const m = String(date.getMinutes()).padStart(2, '0');
    const s = String(date.getSeconds()).padStart(2, '0');
    return `${h}:${m}:${s}`;
}

// ============================================
// 模式切换
// ============================================

function setConnectionMode(mode) {
    state.connectionMode = mode;
    
    elements.modeToggle.querySelectorAll('.mode-btn').forEach(btn => {
        btn.classList.toggle('active', btn.dataset.mode === mode);
    });
    
    const modeNames = {
        manual: '手动确认',
        auto_accept: '自动同意',
        auto_reject: '自动拒绝',
    };
    
    showToast(`已切换为: ${modeNames[mode]}`);
}

// ============================================
// Modal 管理
// ============================================

function showModal(modal) {
    modal.classList.add('show');
}

function hideModal(modal) {
    modal.classList.remove('show');
}

// ============================================
// Toast 通知
// ============================================

function showToast(message, type = 'info') {
    const toast = document.createElement('div');
    toast.className = `toast ${type}`;
    toast.innerHTML = `
        <span class="toast-message">${message}</span>
        <button class="toast-close">
            <svg viewBox="0 0 24 24" width="16" height="16" fill="none" stroke="currentColor" stroke-width="2">
                <path d="M18 6L6 18M6 6l12 12"/>
            </svg>
        </button>
    `;
    
    toast.querySelector('.toast-close').addEventListener('click', () => {
        toast.remove();
    });
    
    elements.toastContainer.appendChild(toast);
    
    // 自动移除
    setTimeout(() => {
        if (toast.parentNode) {
            toast.remove();
        }
    }, 4000);
}

// ============================================
// 工具函数
// ============================================

function copyToClipboard(text) {
    navigator.clipboard.writeText(text).catch(console.error);
}

// ============================================
// 启动
// ============================================

document.addEventListener('DOMContentLoaded', init);

