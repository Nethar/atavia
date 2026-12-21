// Podržení myši chvíli nad náhledem (výřez z matriky, fotka) ukáže obrázek zvětšený přímo
// u náhledu; po odjetí myší, kliknutí nebo posunu stránky zmizí. Použití: <img use:hoverPreview={url}>.
const DELAY = 450;

export function hoverPreview(node: HTMLElement, src: string | null | undefined) {
  let url = src;
  let timer: ReturnType<typeof setTimeout> | undefined;
  let box: HTMLDivElement | null = null;

  function hide() {
    clearTimeout(timer);
    box?.remove();
    box = null;
    window.removeEventListener("scroll", hide, true);
  }

  function show() {
    if (!url || box) return;
    const r = node.getBoundingClientRect();
    box = document.createElement("div");
    box.className = "hover-preview";
    box.setAttribute("aria-hidden", "true");
    Object.assign(box.style, {
      position: "fixed",
      zIndex: "1000",
      pointerEvents: "none",
      padding: "4px",
      background: "var(--bg, #fff)",
      border: "1px solid var(--border, #ccc)",
      borderRadius: "6px",
      boxShadow: "0 8px 28px rgba(0, 0, 0, 0.35)",
      visibility: "hidden",
    });
    const img = document.createElement("img");
    img.src = url;
    img.alt = "";
    Object.assign(img.style, {
      display: "block",
      maxWidth: "min(70vw, 900px)",
      maxHeight: "60vh",
      objectFit: "contain",
      borderRadius: "3px",
    });
    box.appendChild(img);
    document.body.appendChild(box);
    const place = () => {
      if (!box) return;
      const b = box.getBoundingClientRect();
      const gap = 8;
      const below = r.bottom + gap + b.height <= window.innerHeight || r.top < b.height + gap;
      const top = below ? Math.min(r.bottom + gap, window.innerHeight - b.height - gap) : r.top - gap - b.height;
      const left = Math.max(gap, Math.min(r.left + r.width / 2 - b.width / 2, window.innerWidth - b.width - gap));
      box.style.top = `${Math.max(gap, top)}px`;
      box.style.left = `${left}px`;
      box.style.visibility = "visible";
    };
    if (img.complete) place();
    else {
      img.onload = place;
      img.onerror = hide;
    }
    window.addEventListener("scroll", hide, true);
  }

  function enter() {
    clearTimeout(timer);
    timer = setTimeout(show, DELAY);
  }

  node.addEventListener("pointerenter", enter);
  node.addEventListener("pointerleave", hide);
  node.addEventListener("pointerdown", hide);
  return {
    update(next: string | null | undefined) {
      url = next;
      hide();
    },
    destroy() {
      hide();
      node.removeEventListener("pointerenter", enter);
      node.removeEventListener("pointerleave", hide);
      node.removeEventListener("pointerdown", hide);
    },
  };
}
