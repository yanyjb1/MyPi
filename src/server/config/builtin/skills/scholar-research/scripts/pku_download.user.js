// ==UserScript==
// @name         北大法宝HTML下载
// @namespace    http://tampermonkey.net/
// @version      1.0.4
// @description  下载第一个 div.content，固定 pku.html，无弹窗，按钮在高亮设置旁；AI条旨默认不勾选
// @icon         https://www.pkulaw.com/favicon.ico
// @match        https://www.pkulaw.com/chl/*
// @match        https://www.pkulaw.com/pfnl/*
// @match        https://www.pkulaw.com/qikauthor_qikan/*
// @match        https://www.pkulaw.com/qikan/*
// @match        https://www.pkulaw.com/lar/*
// @grant        none
// @license      MIT
// ==/UserScript==

(function () {
    'use strict';

    function uncheckAiFtyz() {
        const cb = document.querySelector('#cbFtyz');
        if (cb && cb.checked) {
            cb.checked = false;
            cb.dispatchEvent(new Event('change', { bubbles: true }));
        }
    }

    function init() {
        // AI条旨默认不选中（页面 HTML 写死了 checked，这里取消）
        uncheckAiFtyz();
        // 页面自身 JS 可能异步重新勾选，延迟复核一次
        setTimeout(uncheckAiFtyz, 300);

        // 防止重复添加
        if (document.querySelector('#pku-download-btn')) return;

        const link = document.createElement('a');
        link.id = 'pku-download-btn';
        link.href = 'javascript:void(0)';
        link.textContent = '下载HTML';
        // 模仿原站链接样式（与 "English" 一致）
        Object.assign(link.style, {
            display: 'inline-block',
            marginLeft: '12px',
            color: '#0066cc',
            cursor: 'pointer',
            textDecoration: 'none',
            fontSize: '14px',
            background: 'transparent',
            border: 'none',
            padding: '0',
            fontFamily: 'inherit',
            verticalAlign: 'middle'
        });
        link.addEventListener('mouseenter', () => link.style.textDecoration = 'underline');
        link.addEventListener('mouseleave', () => link.style.textDecoration = 'none');

        link.addEventListener('click', (e) => {
            e.preventDefault();
            downloadContent();
        });

        // 插入位置：统一贴在高亮设置（.highlight）旁，所有页面都有；万一没有再回退标题栏
        const host = document.querySelector('div.highlight');
        if (host) {
            host.appendChild(link);
        } else {
            const titleEl = document.querySelector('h2.title');
            if (titleEl) titleEl.appendChild(link);
        }
    }

    async function downloadContent() {
        // 下载前确保 AI条旨未勾选，避免下载的 HTML 包含 AI 条旨内容；
        // 等待片刻让页面脚本完成 DOM 更新后再序列化
        uncheckAiFtyz();
        await new Promise(resolve => setTimeout(resolve, 100));

        const contentDiv = document.querySelector('div.content');
        if (!contentDiv) return;

        const contentHTML = contentDiv.outerHTML;
        let styleText = '';
        document.querySelectorAll('style').forEach(tag => styleText += tag.textContent + '\n');

        const fullHTML = `<!DOCTYPE html>
<html>
<head>
    <meta charset="UTF-8">
    <title>${document.title}</title>
    <style>
        * { margin:0; padding:0; box-sizing:border-box; }
        body { background:#f5f5f5; padding:30px 20px; font-family:'宋体',serif; line-height:1.8; }
        .content { max-width:1000px; margin:0 auto; background:#fff; padding:40px 50px; border-radius:8px; box-shadow:0 2px 12px rgba(0,0,0,0.08); }
        ${styleText}
    </style>
</head>
<body>
    ${contentHTML}
</body>
</html>`;

        const blob = new Blob([fullHTML], { type: 'text/html;charset=utf-8' });
        const url = URL.createObjectURL(blob);
        const a = document.createElement('a');
        a.href = url;
        a.download = 'pku.html';  // 固定文件名，重复自动加 (1) 等
        document.body.appendChild(a);
        a.click();
        document.body.removeChild(a);
        setTimeout(() => URL.revokeObjectURL(url), 3000);
    }

    if (document.readyState === 'loading') {
        document.addEventListener('DOMContentLoaded', init);
    } else {
        init();
    }
})();
