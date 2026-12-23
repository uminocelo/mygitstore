<script lang="ts">
  interface Props {
    size?: number;
  }

  let { size = 34 }: Props = $props();
</script>

<svg
  width={size}
  height={size}
  viewBox="0 0 100 100"
  fill="none"
  xmlns="http://www.w3.org/2000/svg"
  aria-hidden="true"
>
  <defs>
    <clipPath id="hex-clip">
      <path
        d="M45.5 6.8 C48.3 5.2 51.7 5.2 54.5 6.8 L86.5 25.3 C89.3 26.9 91 29.9 91 33.1 L91 66.9 C91 70.1 89.3 73.1 86.5 74.7 L54.5 93.2 C51.7 94.8 48.3 94.8 45.5 93.2 L13.5 74.7 C10.7 73.1 9 70.1 9 66.9 L9 33.1 C9 29.9 10.7 26.9 13.5 25.3 Z"
      />
    </clipPath>
  </defs>

  <g clip-path="url(#hex-clip)">
    <!-- Top facet: Play Store Green -->
    <polygon points="0,0 100,0 50,50" fill="#28a855" />
    <!-- Left facet: Play Store Blue -->
    <polygon points="0,0 50,50 0,100" fill="#0088f8" />
    <!-- Right facet: Play Store Yellow -->
    <polygon points="100,0 100,100 50,50" fill="#ffbc00" />
    <!-- Bottom facet: Play Store Red -->
    <polygon points="0,100 100,100 50,50" fill="#ea4335" />
  </g>

  <!-- White Git branch mark -->
  <g
    stroke="#ffffff"
    stroke-width="6.5"
    stroke-linecap="round"
    stroke-linejoin="round"
  >
    <line x1="33" y1="21" x2="50" y2="38" />
    <line x1="50" y1="38" x2="50" y2="68" />
    <line x1="50" y1="38" x2="67" y2="55" />
  </g>
  <circle cx="50" cy="38" r="7.5" fill="#ffffff" />
  <circle cx="50" cy="68" r="7.5" fill="#ffffff" />
  <circle cx="67" cy="55" r="7.5" fill="#ffffff" />
</svg>
