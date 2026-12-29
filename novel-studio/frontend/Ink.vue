<script setup lang="ts">
function ridge(y: number, h: number, seed: number) {
  let d = "M0 300 ";
  for (let x = 0; x <= 1200; x += 3) {
    const j = x + seed;
    const z =
      Math.sin(j / 67) +
      0.45 * Math.sin(j / 27) +
      0.24 * Math.cos(j / 15) +
      0.08 * Math.sin(j / 5) +
      0.03 * Math.sin(j * 121);
    d += " L" + x + " " + (y + h * (z * 0.53 + 0.45 * Math.sin(j / 146)));
  }
  return d + " V300Z";
}
</script>
<template>
  <svg
    class="ink"
    viewBox="0 0 1200 300"
    preserveAspectRatio="xMidYMid slice"
    xmlns="http://www.w3.org/2000/svg"
  >
    <defs>
      <linearGradient id="fade">
        <stop offset="0" stop-color="var(--mountain0,#ecece0)" />
        <stop offset=".29" stop-color="var(--mountain0,#ecece0)" />
        <stop
          offset=".66"
          stop-color="var(--mountain0,#ecece0)"
          stop-opacity="0"
        />
      </linearGradient>
      <linearGradient id="mist" x2="0" y2="1">
        <stop stop-color="var(--mountain4,#607f73)" />
        <stop offset="1" stop-color="var(--mountain5,#cfd9c9)" />
      </linearGradient>
      <filter id="grain">
        <feTurbulence
          type="fractalNoise"
          baseFrequency=".68"
          numOctaves="3"
          stitchTiles="stitch"
        />
      </filter>
    </defs>
    <path fill="var(--mountain0,#ecece0)" d="M0 0H1200V300H0Z" />
    <circle cx="840" cy="112" r="52" fill="var(--mountain1,#da8963)" />
    <path :d="ridge(148, 60, 5)" fill="var(--mountain2,#cad3c5)" />
    <path
      :d="ridge(172, 89, 301)"
      fill="var(--mountain3,#91aca0)"
      opacity=".75"
    />
    <path :d="ridge(220, 58, 751)" fill="url(#mist)" />
    <path d="M0 207 H1200 V300H0Z" fill="var(--mountain6,#e0e5d9)" />
    <g stroke="var(--mountain7,#94ac9e)" opacity=".7">
      <path
        v-for="n in 45"
        :key="n"
        :d="
          'M' +
          (490 + ((n * 97) % 675)) +
          ' ' +
          (210 + n * 1.9) +
          'h' +
          (n % 6) * 17
        "
      />
    </g>
    <path
      d="M1200 125 Q1148 163 1090 194T934 229L1200 235Z"
      fill="var(--mountain8,#577b6f)"
    />
    <g
      v-for="n in 47"
      :key="n"
      :transform="
        'translate(' +
        (978 + n * 5) +
        ',' +
        (232 - (n / 9) ** 2 * 3) +
        ') scale(' +
        (0.38 + (n % 4) * 0.15 + n * 0.018) +
        ')'
      "
      fill="var(--mountain9,#446a5e)"
    >
      <path
        d="M0 0V-40L-4-25L-2-26L-8-16L-4-17L-11-6L-1-9L-1 1H1V-9L11-7L5-17L8-15L3-24L5-24L0-40Z"
      />
    </g>
    <path
      d="M1200 201L1110 231 976 247 916 265 825 275 760 300H1200Z"
      fill="var(--mountain10,#305449)"
    />
    <path
      d="M0 260L440 165 570 215 673 257 734 265 526 275 0 300Z"
      fill="var(--mountain11,#64877b)"
    />
    <path
      d="M751 243q28 5 60-2l-8 7-42 1zM779 239l0-16 14 16z"
      fill="var(--mountain12,#364f48)"
    />
    <g
      fill="none"
      stroke="var(--mountain13,#36594e)"
      stroke-width="1.8"
      stroke-linecap="round"
    >
      <path
        d="M685 92q7-2 11 4 4-8 11-9m-46 22q6-1 9 3 3-6 8-7m47-35q6-1 9 3 3-6 8-7"
      />
    </g>
    <rect width="1200" height="300" fill="url(#fade)" />
    <rect width="1200" height="300" filter="url(#grain)" opacity=".12" />
  </svg>
</template>
