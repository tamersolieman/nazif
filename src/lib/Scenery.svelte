<script lang="ts">
  const stars = Array.from({ length: 40 }, (_, i) => ({ x: ((i * 197) % 1180) + 10, y: ((i * 83) % 330) + 20, r: 1 + (i % 3) * 0.6 }))
  const puff = 'M20 70 C-8 70 -8 34 24 34 C24 4 70 -6 86 22 C104 6 140 16 138 42 C170 40 172 70 144 70 Z'
  const clouds = [
    { at: 'translate(120 110) scale(.9)', opacity: 0.8, seconds: 38 },
    { at: 'translate(620 80) scale(.55)', opacity: 0.6, seconds: 52 },
    { at: 'translate(930 250) scale(.7)', opacity: 0.7, seconds: 45 },
  ]
</script>

<!-- Each moving part is its own layer, so the system only slides finished pictures instead of redrawing the scene. -->
<div class="scene" aria-hidden="true">
  <svg viewBox="0 0 1200 780" preserveAspectRatio="xMidYMax slice">
    <rect x="-600" y="-600" width="2400" height="1980" fill="var(--sky1)" />
    <path d="M-600 300 H0 Q300 250 600 300 T1200 300 H1800 V1380 H-600Z" fill="var(--sky2)" />
    <circle cx="1050" cy="130" r="46" fill="var(--sun)" />
    <circle class="night" cx="1030" cy="118" r="42" fill="var(--sky1)" />
  </svg>
  {#each [0, 1] as group}
    <svg class="night twinkle" style="animation-delay: {group * -2}s" viewBox="0 0 1200 780" preserveAspectRatio="xMidYMax slice">
      {#each stars.filter((_, i) => i % 2 === group) as s}<circle cx={s.x} cy={s.y} r={s.r} fill="#f7f8f9" />{/each}
    </svg>
  {/each}
  {#each clouds as c}
    <svg class="drift" style="animation-duration: {c.seconds}s" viewBox="0 0 1200 780" preserveAspectRatio="xMidYMax slice">
      <path d={puff} transform={c.at} fill="var(--cloud)" opacity={c.opacity} />
    </svg>
  {/each}
  <svg viewBox="0 0 1200 780" preserveAspectRatio="xMidYMax slice">
    <path d="M0 620 C200 520 380 560 560 616 C760 678 960 540 1200 560 V780 H0Z" fill="var(--h1)" />
    <path d="M0 690 C180 610 420 640 620 676 C820 712 980 620 1200 650 V780 H0Z" fill="var(--h2)" />
    <path d="M742 536 Q850 566 968 530" fill="none" stroke="var(--sky-fg)" stroke-width="2" opacity=".55" />
    <path d="M742 534 V640 M968 528 V628" stroke="var(--tree)" stroke-width="6" stroke-linecap="round" />
    <g transform="translate(1032 552)">
      <rect y="34" width="92" height="62" rx="4" fill="var(--house)" />
      <path d="M-12 40 L46 -6 L104 40 Z" fill="var(--roof)" />
      <rect x="16" y="54" width="22" height="22" rx="3" fill="var(--window)" />
      <rect x="56" y="58" width="20" height="38" rx="3" fill="var(--roof)" />
    </g>
    <g fill="var(--tree)"><circle cx="1150" cy="590" r="36" /><circle cx="1122" cy="612" r="26" /><rect x="1141" y="610" width="10" height="46" /></g>
    <path d="M0 740 C240 690 480 752 720 728 C920 708 1080 700 1200 722 V780 H0Z" fill="var(--h3)" />
  </svg>
  <svg class="cloth" viewBox="0 0 1200 780" preserveAspectRatio="xMidYMax slice">
    <path d="M766 542 q28 6 52 8 q10 36 22 62 q-34 -10 -68 4 q4 -40 -6 -74Z" fill="var(--cloth)" />
    <path d="M842 551 q22 1 40 -2 q6 26 20 44 q-28 -4 -54 8 q2 -28 -6 -50Z" fill="var(--cloth2)" />
    <path d="M906 546 q16 -3 30 -7 q8 30 22 46 q-22 -2 -40 10 q-2 -26 -12 -49Z" fill="var(--cloth)" />
  </svg>
</div>

<style>
  .scene { position: absolute; inset: 0; overflow: hidden; pointer-events: none; }
  :global([dir='rtl']) .scene { transform: scaleX(-1); }
  svg { position: absolute; inset: 0; width: 100%; height: 100%; }
  .night { display: none; }
  :global([data-theme='dark']) .night { display: block; }
  .drift { will-change: transform; animation: drift ease-in-out infinite alternate; }
  .twinkle { will-change: opacity; animation: twinkle 4s ease-in-out infinite alternate; }
  /* The line the washing hangs from is about 70% down the picture. */
  .cloth { will-change: transform; transform-origin: 71% 70%; animation: sway 3.6s ease-in-out infinite alternate; }
  @keyframes drift { from { transform: translateX(-30px); } to { transform: translateX(30px); } }
  @keyframes twinkle { from { opacity: .25; } to { opacity: .8; } }
  @keyframes sway { from { transform: skewX(-2deg); } to { transform: skewX(2.5deg); } }
</style>
