<template>
  <div class="home-ws">
    <div class="home-bg" aria-hidden="true">
      <span class="bg-grid"></span>
      <span class="bg-glow g1"></span>
      <span class="bg-glow g2"></span>
      <span class="bg-glow g3"></span>
    </div>

    <div class="welcome">
      <div class="welcome-hero">
        <span class="welcome-brand">DBMind</span>
        <h1>{{ title || $t('plat.home.welcome') }}</h1>
        <p>{{ tip || $t('plat.home.welcomeTip') }}</p>
      </div>

      <div class="welcome-actions" :class="'cols-' + (cols || 3)">
        <slot />
      </div>
    </div>
  </div>
</template>

<script setup>
defineProps({ title: String, tip: String, cols: { type: Number, default: 3 } })
</script>

<!-- 非 scoped：卡片是各页面的 slot 内容，样式必须能命中它们（三处欢迎页共用同一套视觉） -->
<style>
.home-ws { height: 100%; position: relative; overflow: auto; display: flex; align-items: center; justify-content: center; padding: 28px; }
.home-bg { position: absolute; inset: 0; overflow: hidden; pointer-events: none; }
.bg-grid { position: absolute; inset: 0; background-image: linear-gradient(to right, var(--dc-border-soft) 1px, transparent 1px), linear-gradient(to bottom, var(--dc-border-soft) 1px, transparent 1px); background-size: 44px 44px; opacity: .35; mask-image: radial-gradient(ellipse 78% 72% at 50% 45%, #000 30%, transparent 100%); }
.bg-glow { position: absolute; border-radius: 50%; filter: blur(72px); opacity: .5; }
.bg-glow.g1 { width: 480px; height: 480px; left: -120px; top: -140px; background: radial-gradient(circle, rgba(79, 140, 255, .34), transparent 70%); }
.bg-glow.g2 { width: 460px; height: 460px; right: -120px; bottom: -150px; background: radial-gradient(circle, rgba(74, 222, 128, .22), transparent 70%); }
.bg-glow.g3 { width: 360px; height: 360px; left: 46%; top: 22%; background: radial-gradient(circle, rgba(139, 92, 246, .16), transparent 70%); }

.welcome { position: relative; z-index: 1; width: 100%; max-width: 940px; }
.welcome-hero { text-align: center; margin-bottom: 34px; }
.welcome-brand {
  display: inline-flex; align-items: center; justify-content: center;
  height: 24px; padding: 0 12px; margin-bottom: 16px;
  border-radius: 999px; border: 1px solid var(--dc-border);
  background: var(--dc-primary-wash, rgba(79, 140, 255, .08));
  color: var(--dc-primary);
  font-size: 11.5px; font-weight: 700; letter-spacing: 1.6px; text-transform: uppercase;
}
.welcome-hero h1 {
  margin: 0; font-size: 28px; font-weight: 750; letter-spacing: .4px;
  color: var(--dc-text-strong);
  background: linear-gradient(92deg, var(--dc-text-strong) 12%, var(--dc-primary) 58%, var(--dc-purple, #8b5cf6) 100%);
  -webkit-background-clip: text; background-clip: text; -webkit-text-fill-color: transparent;
}
.welcome-hero p { margin: 10px auto 0; max-width: 560px; font-size: 13.5px; line-height: 1.65; color: var(--dc-text-dim); }

.welcome-actions { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 18px; }
.welcome-actions.cols-2 { grid-template-columns: repeat(2, minmax(0, 1fr)); max-width: 640px; margin: 0 auto; }
.action-card {
  position: relative; overflow: hidden; display: flex; flex-direction: column; align-items: flex-start; gap: 16px;
  min-height: 176px; padding: 22px 22px 20px; border-radius: 16px; border: 1px solid var(--dc-border);
  background: linear-gradient(160deg, var(--dc-bg-card), var(--dc-bg-soft));
  box-shadow: 0 10px 30px rgba(0, 0, 0, .10); color: inherit; font: inherit; text-align: left;
  cursor: pointer; transition: transform .18s ease, border-color .18s ease, box-shadow .18s ease;
}
.action-card::before { content: ''; position: absolute; inset: 0 0 auto 0; height: 3px; opacity: .9; }
.action-card.host::before { background: linear-gradient(90deg, #4f8cff, #7cb0ff); }
.action-card.db::before   { background: linear-gradient(90deg, #34d399, #6ee7b7); }
.action-card.ai::before   { background: linear-gradient(90deg, #8b5cf6, #c084fc); }
.action-card.curl::before { background: linear-gradient(90deg, #8b5cf6, #c084fc); }
.action-card.api::before  { background: linear-gradient(90deg, #4f8cff, #7cb0ff); }
.action-card.capture::before { background: linear-gradient(90deg, #34d399, #6ee7b7); }
.action-card.settings::before { background: linear-gradient(90deg, #8b5cf6, #c084fc); }
.action-card.query::before { background: linear-gradient(90deg, #f59e0b, #fcd34d); }
.action-card:hover { transform: translateY(-4px); border-color: var(--dc-primary); box-shadow: 0 16px 40px rgba(0, 0, 0, .18); }
.action-card.host:hover { border-color: #4f8cff; }
.action-card.db:hover   { border-color: #34d399; }
.action-card.ai:hover   { border-color: #8b5cf6; }
.action-card.curl:hover { border-color: #8b5cf6; }
.action-card.api:hover  { border-color: #4f8cff; }
.action-card.capture:hover { border-color: #34d399; }
.action-card.settings:hover { border-color: #8b5cf6; }
.action-card.query:hover { border-color: #f59e0b; }

.ac-ic { width: 48px; height: 48px; border-radius: 13px; display: flex; align-items: center; justify-content: center; font-size: 24px; flex-shrink: 0; }
.action-card.host .ac-ic { color: #4f8cff; background: rgba(79, 140, 255, .14); }
.action-card.db .ac-ic   { color: #34d399; background: rgba(52, 211, 153, .14); }
.action-card.ai .ac-ic   { color: #a78bfa; background: rgba(139, 92, 246, .14); }
.action-card.curl .ac-ic { color: #a78bfa; background: rgba(139, 92, 246, .14); }
.action-card.api .ac-ic  { color: #4f8cff; background: rgba(79, 140, 255, .14); }
.action-card.capture .ac-ic { color: #34d399; background: rgba(52, 211, 153, .14); }
.action-card.settings .ac-ic { color: #a78bfa; background: rgba(139, 92, 246, .14); }
.action-card.query .ac-ic { color: #f59e0b; background: rgba(245, 158, 11, .14); }
.ac-body { display: flex; flex-direction: column; gap: 6px; min-width: 0; flex: 1; }
.ac-title { font-size: 16px; font-weight: 650; color: var(--dc-text-strong); }
.ac-hint { font-size: 12px; line-height: 1.6; color: var(--dc-text-dim); }
.ac-arrow { position: absolute; right: 20px; bottom: 20px; font-size: 15px; color: var(--dc-text-weak); transition: transform .18s ease, color .18s ease; }
.action-card:hover .ac-arrow { transform: translateX(3px); color: var(--dc-primary); }
.action-card.host:hover .ac-arrow { color: #4f8cff; }
.action-card.db:hover .ac-arrow   { color: #34d399; }
.action-card.ai:hover .ac-arrow   { color: #a78bfa; }
.action-card.curl:hover .ac-arrow { color: #a78bfa; }
.action-card.api:hover .ac-arrow  { color: #4f8cff; }
.action-card.capture:hover .ac-arrow { color: #34d399; }
.action-card.settings:hover .ac-arrow { color: #a78bfa; }
.action-card.query:hover .ac-arrow { color: #f59e0b; }

/* 浅色主题：网格与光晕要在白底上收敛，卡片阴影变轻、描边更清楚，避免发灰发脏 */
html[data-theme="light"] .bg-grid { opacity: .55; }
html[data-theme="light"] .bg-glow { opacity: .3; filter: blur(80px); }
html[data-theme="light"] .bg-glow.g1 { background: radial-gradient(circle, rgba(79, 140, 255, .26), transparent 70%); }
html[data-theme="light"] .bg-glow.g2 { background: radial-gradient(circle, rgba(52, 211, 153, .2), transparent 70%); }
html[data-theme="light"] .bg-glow.g3 { background: radial-gradient(circle, rgba(139, 92, 246, .14), transparent 70%); }
html[data-theme="light"] .welcome-brand {
  background: rgba(79, 140, 255, .08);
  border-color: rgba(79, 140, 255, .22);
  color: #2563eb;
}
html[data-theme="light"] .welcome-hero h1 {
  background: linear-gradient(92deg, #0f172a 10%, #2563eb 58%, #7c3aed 100%);
  -webkit-background-clip: text; background-clip: text; -webkit-text-fill-color: transparent;
}
html[data-theme="light"] .welcome-hero p { color: #64748b; }
html[data-theme="light"] .action-card {
  background: linear-gradient(160deg, #ffffff, #f6f8fc);
  border-color: #e2e8f0;
  box-shadow: 0 4px 14px rgba(15, 23, 42, .05), 0 1px 2px rgba(15, 23, 42, .04);
}
html[data-theme="light"] .action-card:hover {
  box-shadow: 0 14px 34px rgba(15, 23, 42, .10);
}
html[data-theme="light"] .action-card.host .ac-ic { color: #2563eb; background: rgba(37, 99, 235, .1); }
html[data-theme="light"] .action-card.db .ac-ic { color: #059669; background: rgba(5, 150, 105, .1); }
html[data-theme="light"] .action-card.ai .ac-ic { color: #7c3aed; background: rgba(124, 58, 237, .1); }
html[data-theme="light"] .action-card.curl .ac-ic { color: #7c3aed; background: rgba(124, 58, 237, .1); }
html[data-theme="light"] .action-card.api .ac-ic { color: #2563eb; background: rgba(37, 99, 235, .1); }
html[data-theme="light"] .action-card.capture .ac-ic { color: #059669; background: rgba(5, 150, 105, .1); }
html[data-theme="light"] .action-card.settings .ac-ic { color: #7c3aed; background: rgba(124, 58, 237, .1); }
html[data-theme="light"] .action-card.query .ac-ic { color: #d97706; background: rgba(217, 119, 6, .1); }
html[data-theme="light"] .ac-title { color: #0f172a; }
html[data-theme="light"] .ac-hint { color: #64748b; }
html[data-theme="light"] .ac-arrow { color: #94a3b8; }

@media (max-width: 860px) {
  .welcome-actions, .welcome-actions.cols-2 { grid-template-columns: 1fr; max-width: 440px; margin: 0 auto; }
  .action-card { min-height: 132px; }
}
</style>
