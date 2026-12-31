<script lang="ts" module>
  // Obrysové ikony tlačítek (kresba ve stylu Lucide, 24 × 24). Barvu bere z textu.
  const PATHS = {
    undo: '<path d="M9 14 4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11"/>',
    redo: '<path d="m15 14 5-5-5-5"/><path d="M20 9H9.5a5.5 5.5 0 0 0 0 11H13"/>',
    back: '<path d="M19 12H5"/><path d="m12 19-7-7 7-7"/>',
    forward: '<path d="M5 12h14"/><path d="m12 5 7 7-7 7"/>',
    home: '<path d="M3 10.5 12 3l9 7.5"/><path d="M5 9v11h14V9"/><path d="M10 20v-6h4v6"/>',
    search: '<circle cx="11" cy="11" r="7"/><path d="m20 20-3.5-3.5"/>',
    enlarge: '<path d="M15 3h6v6"/><path d="m21 3-7 7"/><path d="M9 21H3v-6"/><path d="m3 21 7-7"/>',
    // postranní panel: šipka ukazuje, kam se seznam zasune nebo vysune
    panelHide: '<rect x="3" y="4" width="18" height="16" rx="2.5"/><path d="M9 4v16"/><path d="m16.5 9-3 3 3 3"/>',
    panelShow: '<rect x="3" y="4" width="18" height="16" rx="2.5"/><path d="M9 4v16"/><path d="m13.5 9 3 3-3 3"/>',
    // levý pruh (features/side-bar)
    card: '<rect x="3" y="4" width="18" height="16" rx="2"/><circle cx="9" cy="10" r="2.2"/><path d="M5.5 16.5c.6-2 6.4-2 7 0"/><path d="M15 9h3.5"/><path d="M15 13h3.5"/>',
    tree: '<rect x="8.5" y="15" width="7" height="6" rx="1"/><rect x="2.5" y="3" width="7" height="6" rx="1"/><rect x="14.5" y="3" width="7" height="6" rx="1"/><path d="M6 9v3h12V9"/><path d="M12 12v3"/>',
    pin: '<path d="M12 16v5"/><path d="M8 3h8"/><path d="M9 3v6l-3.5 4.5V16h13v-2.5L15 9V3"/>',
    plus: '<path d="M12 5v14"/><path d="M5 12h14"/>',
    more: '<circle cx="5" cy="12" r="1"/><circle cx="12" cy="12" r="1"/><circle cx="19" cy="12" r="1"/>',
    pencil: '<path d="M4 20l1-4L16.5 4.5a2.1 2.1 0 0 1 3 3L8 19z"/><path d="m14.5 6.5 3 3"/>',
    personAdd: '<circle cx="10" cy="8" r="3.5"/><path d="M3.5 20c.5-7 12.5-7 13 0"/><path d="M19 6v6"/><path d="M16 9h6"/>',
    thinner: '<path d="m17 6-6 6 6 6"/><path d="m11 6-6 6 6 6"/>',
    wider: '<path d="m7 6 6 6-6 6"/><path d="m13 6 6 6-6 6"/>',
    proven: '<path d="m12 3 8 3v6c0 4.5-3.4 7.6-8 9-4.6-1.4-8-4.5-8-9V6z"/><path d="m8.5 12 2.5 2.5 4.5-5"/>',
    missing: '<circle cx="12" cy="12" r="9" stroke-dasharray="3 3"/><path d="M12 8v5"/><path d="M12 16h.01"/>',
    checks: '<path d="m4 7 2 2 3-4"/><path d="m4 16 2 2 3-4"/><path d="M13 7h7"/><path d="M13 16h7"/>',
    source: '<path d="M6 3h9l4 4v14H6z"/><path d="M14 3v5h5"/><path d="M9 12h7"/><path d="M9 16h7"/>',
    photo: '<rect x="3" y="4" width="18" height="16" rx="2"/><path d="m4 17 5-5 4 4 3-3 4 4"/><circle cx="15.5" cy="8.5" r="1"/>',
    fan: '<path d="M2.5 18a9.5 9.5 0 0 1 19 0z"/><path d="M8 18a4 4 0 0 1 8 0"/><path d="M12 8.5V14"/><path d="m5.3 11.3 3.9 3.9"/><path d="m18.7 11.3-3.9 3.9"/>',
    map: '<path d="M12 21c4-4.5 6-7.7 6-11a6 6 0 0 0-12 0c0 3.3 2 6.5 6 11z"/><circle cx="12" cy="10" r="2"/>',
    stats: '<path d="M4 20h16"/><path d="M7 20v-7"/><path d="M12 20V5"/><path d="M17 20v-10"/>',
    calendar: '<rect x="4" y="5" width="16" height="15" rx="2"/><path d="M4 10h16"/><path d="M8 3v4"/><path d="M16 3v4"/>',
    print: '<path d="M7 8V3h10v5"/><path d="M7 17H4V9h16v8h-3"/><path d="M7 14h10v7H7z"/>',
    web: '<circle cx="12" cy="12" r="9"/><path d="M3 12h18"/><path d="M12 3c3 3 3 15 0 18"/><path d="M12 3c-3 3-3 15 0 18"/>',
    video: '<rect x="3" y="5" width="18" height="14" rx="2"/><path d="m10 9 5 3-5 3z"/>',
    book: '<path d="M5 4h13v16H6.5A1.5 1.5 0 0 1 5 18.5z"/><path d="M5 17.5h13"/><path d="M9 8h5"/>',
    fileAdd: '<path d="M12 21H6V3h8l5 5v4"/><path d="M14 3v5h5"/><path d="M18 15v6"/><path d="M15 18h6"/>',
    fileIn: '<path d="M12 3v11"/><path d="m8 10 4 4 4-4"/><path d="M4 16v4h16v-4"/>',
    fileOut: '<path d="M12 14V3"/><path d="m8 7 4-4 4 4"/><path d="M4 16v4h16v-4"/>',
    folderIn: '<path d="M3 5h6l2 3h10v12H3z"/><path d="M12 11v5.5"/><path d="m9.5 14 2.5 2.5 2.5-2.5"/>',
    backup: '<path d="M4 8h16v12H4z"/><path d="M3 4h18v4H3z"/><path d="M10 12h4"/>',
    settings:
      '<path d="M12.2 2h-.4a2 2 0 0 0-2 2v.2a2 2 0 0 1-1 1.7l-.4.3a2 2 0 0 1-2 0l-.2-.1a2 2 0 0 0-2.7.7l-.2.4a2 2 0 0 0 .7 2.7l.2.1a2 2 0 0 1 1 1.7v.6a2 2 0 0 1-1 1.7l-.2.1a2 2 0 0 0-.7 2.7l.2.4a2 2 0 0 0 2.7.7l.2-.1a2 2 0 0 1 2 0l.4.3a2 2 0 0 1 1 1.7v.2a2 2 0 0 0 2 2h.4a2 2 0 0 0 2-2v-.2a2 2 0 0 1 1-1.7l.4-.3a2 2 0 0 1 2 0l.2.1a2 2 0 0 0 2.7-.7l.2-.4a2 2 0 0 0-.7-2.7l-.2-.1a2 2 0 0 1-1-1.7v-.6a2 2 0 0 1 1-1.7l.2-.1a2 2 0 0 0 .7-2.7l-.2-.4a2 2 0 0 0-2.7-.7l-.2.1a2 2 0 0 1-2 0l-.4-.3a2 2 0 0 1-1-1.7V4a2 2 0 0 0-2-2z"/><circle cx="12" cy="12" r="3"/>',
  } as const;
  export type IconName = keyof typeof PATHS;
</script>

<script lang="ts">
  let { name, size = 16 }: { name: IconName; size?: number } = $props();
</script>

<svg class="icon" width={size} height={size} viewBox="0 0 24 24" aria-hidden="true">{@html PATHS[name]}</svg>

<style>
  .icon {
    display: block; fill: none; stroke: currentColor; stroke-width: 2;
    stroke-linecap: round; stroke-linejoin: round;
  }
</style>
