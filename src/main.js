// Tauri v2 imports — correct syntax
import { invoke } from '@tauri-apps/api/core';
import { listen }  from '@tauri-apps/api/event';

// ── Charts ────────────────────────────────────────────────────────
const MAX_POINTS = 40;
let chartRPM, chartTemp, chartSpeed;

function makeChart(id, label, color) {
    const ctx = document.getElementById(id).getContext('2d');
    return new Chart(ctx, {
        type: 'line',
        data: {
            labels: [],
            datasets: [{
                label, data: [],
                borderColor: color,
                backgroundColor: color + '22',
                borderWidth: 2, pointRadius: 0, tension: 0.3, fill: true,
            }]
        },
        options: {
            animation: false, responsive: true, maintainAspectRatio: false,
            scales: {
                x: { display: false },
                y: { ticks: { color: '#6b7280', font:{size:10} }, grid: { color: '#1e2130' } }
            },
            plugins: { legend: { labels: { color: '#9ca3af', font:{size:11} } } }
        }
    });
}

function pushChart(chart, value) {
    if (!chart) return;
    chart.data.labels.push('');
    chart.data.datasets[0].data.push(parseFloat(value.toFixed(1)));
    if (chart.data.labels.length > MAX_POINTS) {
        chart.data.labels.shift();
        chart.data.datasets[0].data.shift();
    }
    chart.update('none');
}

// ── Frame log ─────────────────────────────────────────────────────
const tbody   = document.getElementById('frame-tbody');
const counter = document.getElementById('frame-counter');
let frameCount = 0;

function addRow(frame) {
    frameCount++;
    counter.textContent = frameCount + ' frames';
    const sigText = Object.entries(frame.signals || {})
        .map(([k,v]) => `<span class="sig">${k}: <b>${Number(v).toFixed(1)}</b></span>`)
        .join('  ');
    const tr = document.createElement('tr');
    tr.innerHTML = `
        <td style="color:#6b7280">${frame.timestamp_ms}</td>
        <td><span class="id-tag">${frame.id_hex}</span></td>
        <td>${frame.dlc}</td>
        <td class="mono">${(frame.data_hex||[]).join(' ')}</td>
        <td>${sigText||'—'}</td>`;
    tbody.prepend(tr);
    while (tbody.rows.length > 100) tbody.deleteRow(tbody.rows.length - 1);
}

// ── Listener ──────────────────────────────────────────────────────
listen('can_frame', (event) => {
    const f = event.payload;
    addRow(f);
    if (f.signals?.RPM         !== undefined) pushChart(chartRPM,   f.signals.RPM);
    if (f.signals?.Temperature !== undefined) pushChart(chartTemp,  f.signals.Temperature);
    if (f.signals?.FrontLeft   !== undefined) pushChart(chartSpeed, f.signals.FrontLeft);
});

function setStatus(running, msg) {
    const badge = document.getElementById('status-badge');
    badge.textContent      = running ? '🟢 Connected' : '🔴 Disconnected';
    badge.style.background = running ? '#065f46' : '#374151';
    document.getElementById('btn-start').disabled = running;
    document.getElementById('btn-stop').disabled  = !running;
    if (msg) document.getElementById('log-msg').textContent = msg;
}

// ── Button handlers — window pe attach karo ───────────────────────
window.startCAN = async () => {
    const iface = document.getElementById('iface-input').value.trim();
    try {
        const msg = await invoke('cmd_start_can', { iface });
        setStatus(true, msg);
    } catch(e) { alert('Error: ' + e); }
};

window.stopCAN = async () => {
    try {
        const msg = await invoke('cmd_stop_can');
        setStatus(false, msg);
    } catch(e) { console.error(e); }
};

window.loadDBC = async () => {
    try {
        const msg = await invoke('cmd_load_dbc');
        document.getElementById('log-msg').textContent = msg;
    } catch(e) {
        if (e !== 'cancelled') alert('DBC Error: ' + e);
    }
};

window.clearLog = () => {
    tbody.innerHTML = '';
    frameCount = 0;
    counter.textContent = '0 frames';
};

// ── Charts init after Chart.js loads ─────────────────────────────
window.addEventListener('load', () => {
    if (typeof Chart !== 'undefined') {
        chartRPM   = makeChart('chart-rpm',   'RPM',        '#3b82f6');
        chartTemp  = makeChart('chart-temp',  'Temp °C',    '#f59e0b');
        chartSpeed = makeChart('chart-speed', 'Speed km/h', '#10b981');
    }
});